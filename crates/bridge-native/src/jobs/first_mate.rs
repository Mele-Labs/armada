//! A project's first mate: its row pinned at the top of the Jobs list, and its view where a Job opens. The view holds Talk and
//! Record, the area chips, one item it brings at a time with its talk under it, and on the right its errands and what it does
//! on its own. `.armada/documents/first-mate-bridge.html`, approved 2 and 3 Dec 2026.
//!
//! An item is the first mate's own ask, from its session's `waiting_for`. Its answers are rows chosen first and sent with Send:
//! the pick is the first option, with the pixel first mate pointing at it; a chosen row is a field, so its words change in
//! place; the last row is his own answer. An option sent as it reads is its `choice`, and changed words or his own are `text`.
//!
//! An item's read, the Jobs it is about and its area are the first mate's own fields on the item. Which talk a reply joined is
//! Fleet's stamp on it (`join_talk`): the item's, or the plain conversation, which takes the item's place until he goes back.
//! A walk draws all of it from [`MockMate`], with the one line over the question, which the wire does not carry.

use gpui::{px, AnyElement};
use gpui_component::input::{Textarea, TextareaState};
use ipc::{SessionId, WaitingItem};

use super::mate_sprite;

mod record;
use super::*;
use crate::titlebar::parts::{glyph, kbd, tip, Btn, Weight};

const ANSWER: &str = "/sessions/waiting/answer";
const MESSAGE: &str = "/sessions/message";
const LATER: &str = "/sessions/waiting/later";

/// The talk box's draft, per first mate.
fn talk_key(session: &str) -> String {
    format!("first-mate:talk:{session}")
}

/// What an item says beyond its question and answers.
#[derive(Clone, Debug, Default)]
pub(crate) struct Extra {
    /// One line over the question naming what it is about. A walk's only: the wire does not carry it.
    pub from: Option<String>,
    /// The first mate's read, one line.
    pub read: Option<String>,
    /// The Jobs it is about, by id.
    pub about: Vec<String>,
    /// The area it is in.
    pub area: Option<String>,
}

impl Extra {
    fn of(item: &WaitingItem) -> Extra {
        Extra { from: None, read: item.read.clone(), about: item.about_jobs.iter().map(|id| id.as_str().to_string()).collect(), area: item.area.clone() }
    }
}

/// A walk's first mate: each item's extras, its errands, the project's areas, its contract and its talk.
#[derive(Clone, Default)]
pub(crate) struct MockMate {
    pub extras: HashMap<String, Extra>,
    pub errands: Vec<String>,
    /// What he asked it to remind him of: when, and the words.
    pub reminders: Vec<(String, String)>,
    pub areas: Vec<String>,
    pub contract: Option<ipc::FirstMateContract>,
    /// Its talk about one item, oldest first: the item, then whether he said it and the words.
    pub talk: (String, Vec<(bool, String)>),
    /// Talk that is not about the item on screen: words he says that start it, and the first mate's reply. Stands in for
    /// the first mate sorting what he says.
    pub asides: Vec<(String, String)>,
    /// Its record, his last look at it, and the catch-up's sentence, which the wire does not carry yet.
    pub acts: Vec<ipc::FirstMateAct>,
    pub seen: Option<String>,
    pub catch_up: Option<String>,
    /// Notes he left, as Armada's first mate settled them.
    pub notes: Vec<ipc::FirstMateNote>,
}

impl gpui::Global for MockMate {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Talk,
    Record,
}

/// One answer row, as the item draws it.
struct Answer {
    label: SharedString,
    /// The first mate's pick.
    pick: bool,
}

/// The item on show, read from the first mate's session.
struct Item {
    id: String,
    question: SharedString,
    extra: Extra,
    answers: Vec<Answer>,
}

pub(crate) struct MateView {
    list: gpui::WeakEntity<JobsList>,
    session: SharedString,
    focus: FocusHandle,
    tab: Tab,
    area: usize,
    /// The row chosen, by place: past the options is his own answer.
    chosen: Option<usize>,
    /// The item the choice is for: a new item clears it.
    chosen_for: Option<String>,
    /// The chosen row's words, which he may change.
    field: Entity<TextareaState>,
    talk: Entity<TextareaState>,
    /// On mock data: what he answered, put Later and said, which a live Fleet holds itself.
    settled: Vec<String>,
    later: Vec<String>,
    said: Vec<(bool, String)>,
    /// On mock data: the plain conversation under Talk, oldest first, and whether it stands in the item's place now.
    plain: Vec<(bool, String)>,
    aside: bool,
    /// On a live Fleet: how many plain rows there were when he went back to the item. A new one sets it aside again.
    back_at: Option<usize>,
    /// Its open errands as Fleet last answered, read each time the view opens, and the reminders he asked it for.
    errands: Vec<ipc::Errand>,
    _errands: Option<gpui::Task<()>>,
    reminders: Vec<ipc::FirstMateReminder>,
    _reminders: Option<gpui::Task<()>>,
    /// The item's scroll, and a choice waiting to be scrolled into view: a short window keeps the field below the fold.
    scroll: gpui::ScrollHandle,
    reveal: std::rc::Rc<std::cell::Cell<bool>>,
    refused: Option<SharedString>,
    sending: bool,
    log: record::Record,
    /// Its contract as Fleet last answered, read each time the view opens.
    held_contract: Option<ipc::FirstMateContract>,
    _contract: Option<gpui::Task<()>>,
    _subs: Vec<Subscription>,
}

impl MateView {
    pub(super) fn new(list: &Entity<JobsList>, session: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 4).submit_on_enter(true));
        let talk = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 6).placeholder("Ask about this, or tell the first mate anything"));
        if let Some(kept) = crate::drafts::kept(&talk_key(&session), cx) {
            talk.update(cx, |input, cx| input.set_value(kept, window, cx));
        }
        let sends = cx.subscribe_in(&field, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.send(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        let key = talk_key(&session);
        let says = cx.subscribe_in(&talk, window, move |this, state, event: &InputEvent, window, cx| match event {
            InputEvent::Change => crate::drafts::keep(&key, state.read(cx).value().as_ref(), cx),
            InputEvent::PressEnter { secondary: true, .. } => this.say(window, cx),
            _ => {}
        });
        let watch = cx.observe(list, |_, _, cx| cx.notify());
        MateView {
            list: list.downgrade(),
            session,
            focus: cx.focus_handle(),
            tab: Tab::Talk,
            area: 0,
            chosen: None,
            chosen_for: None,
            field,
            talk,
            settled: Vec::new(),
            later: Vec::new(),
            said: Vec::new(),
            plain: Vec::new(),
            aside: false,
            back_at: None,
            errands: Vec::new(),
            _errands: None,
            reminders: Vec::new(),
            _reminders: None,
            scroll: gpui::ScrollHandle::new(),
            reveal: std::rc::Rc::new(std::cell::Cell::new(false)),
            refused: None,
            sending: false,
            log: record::Record::new(window, cx),
            held_contract: None,
            _contract: None,
            _subs: vec![sends, says, watch],
        }
    }

    pub(super) fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    fn mock(cx: &App) -> Option<MockMate> {
        cx.try_global::<MockMate>().cloned()
    }

    fn record<'a>(&self, cx: &'a App) -> Option<&'a SessionRecord> {
        let list = self.list.upgrade()?;
        list.read(cx).mates.iter().find(|one| one.id.as_str() == self.session.as_ref())
    }

    /// The project's areas for the chips: a walk's, else the areas of its items in their order.
    fn areas(&self, cx: &App) -> Vec<String> {
        if let Some(mock) = Self::mock(cx) {
            return mock.areas;
        }
        let mut areas: Vec<String> = Vec::new();
        for area in self.record(cx).into_iter().flat_map(|record| record.waiting_for.iter()).filter_map(|item| item.area.clone()) {
            if !areas.contains(&area) {
                areas.push(area);
            }
        }
        areas
    }

    /// The items it brings, the chosen area's first, then his order, less what he settled here, Later's last.
    fn items(&self, cx: &App) -> Vec<Item> {
        let Some(record) = self.record(cx) else { return Vec::new() };
        let mock = Self::mock(cx);
        let area = self.areas(cx).get(self.area).cloned();
        let extra = |item: &WaitingItem| match &mock {
            Some(mock) => mock.extras.get(&item.id).cloned().unwrap_or_default(),
            None => Extra::of(item),
        };
        let mut waiting: Vec<(&WaitingItem, Extra)> = record.waiting_for.iter().filter(|item| !self.settled.contains(&item.id)).map(|item| (item, extra(item))).collect();
        waiting.sort_by_key(|(item, extra)| (self.later.contains(&item.id), area.is_some() && extra.area.is_some() && extra.area != area, item.order));
        waiting
            .into_iter()
            .map(|(item, extra)| Item {
                id: item.id.clone(),
                question: item.text.clone().into(),
                extra,
                answers: item.options.iter().enumerate().map(|(at, option)| Answer { label: option.label.clone().into(), pick: at == 0 }).collect(),
            })
            .collect()
    }

    /// The thread's words between him and it, oldest first, each with the talk Fleet stamped on it.
    fn thread(&self, cx: &App) -> Vec<Said> {
        let Some(fleet) = self.list.upgrade().and_then(|list| list.read(cx).fleet()) else { return Vec::new() };
        let held = fleet.read(cx).held();
        let Some(thread) = held.threads.get(self.session.as_ref()) else { return Vec::new() };
        thread
            .items
            .iter()
            .filter_map(|item| match item {
                ipc::ThreadItem::Row { row: ipc::SessionRow::Message { from, text, talk, .. } } => match from {
                    ipc::SessionVoice::You => Some(Said { mine: true, words: text.clone(), talk: talk.clone() }),
                    ipc::SessionVoice::Agent => Some(Said { mine: false, words: text.clone(), talk: talk.clone() }),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    /// The item's talk and the plain conversation, each oldest first and its last six. `aside` is which one is on screen.
    fn talks(&self, item: Option<&str>, aside: bool, cx: &App) -> (Vec<(bool, String)>, Vec<(bool, String)>) {
        let (mut about, mut plain) = match Self::mock(cx) {
            Some(mock) => {
                let (about, said) = mock.talk;
                let said = said.into_iter().map(|(mine, words)| Said { mine, words, talk: Some(about.clone()) }).collect();
                (sorted(said, item, aside).0, self.plain.clone())
            }
            None => sorted(self.thread(cx), item, aside),
        };
        about.extend(self.said.iter().cloned());
        let last = |mut said: Vec<(bool, String)>| {
            let from = said.len().saturating_sub(6);
            said.split_off(from)
        };
        (last(about), last(std::mem::take(&mut plain)))
    }

    /// Whether the plain conversation stands in the item's place: the first mate joined it, and nothing new was said
    /// there since he went back to the item.
    fn aside(&self, cx: &App) -> bool {
        if Self::mock(cx).is_some() {
            return self.aside;
        }
        let joined = self.record(cx).and_then(|record| record.hosted.as_ref()).and_then(|hosted| hosted.talk.as_deref()) == Some("");
        joined && self.back_at.is_none_or(|at| plain_replies(&self.thread(cx)) > at)
    }

    fn contract(&self, cx: &App) -> Option<ipc::FirstMateContract> {
        Self::mock(cx).and_then(|mock| mock.contract).or_else(|| self.held_contract.clone())
    }

    /// Read its contract from Fleet, for what it does on its own: he may have changed it in Settings since.
    /// The list hands in its project and port: it is being updated while it opens the view.
    pub(super) fn read_contract(&mut self, project: String, port: u16, cx: &mut Context<Self>) {
        let route = format!("/projects/project/{}/first_mate", crate::link::percent_encoded(&project));
        let read = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            match runtime.block_on(crate::transport::get(port, &route))? {
                (200, bytes) => ipc::decode::<ipc::FirstMateContract>("FirstMateContract", &bytes).map_err(|why| why.to_string()),
                (status, bytes) => Err(crate::refusal::Refusal::read("GET", &route, status, &bytes).to_string()),
            }
        });
        self._contract = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(contract) => {
                    this.held_contract = Some(contract);
                    cx.notify();
                }
                Err(why) => Note::warn("the first mate's contract was not read").field("why", why.as_str()).emit(),
            });
        }));
    }

    /// Read its errands from Fleet: it sets and ends them as he talks to it.
    pub(super) fn read_errands(&mut self, project: String, port: u16, cx: &mut Context<Self>) {
        let route = format!("/projects/project/{}/first_mate/errands", crate::link::percent_encoded(&project));
        let read = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            match runtime.block_on(crate::transport::get(port, &route))? {
                (200, bytes) => ipc::decode::<ipc::Errands>("Errands", &bytes).map_err(|why| why.to_string()),
                (status, bytes) => Err(crate::refusal::Refusal::read("GET", &route, status, &bytes).to_string()),
            }
        });
        self._errands = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(errands) => {
                    this.errands = errands.errands.into_iter().filter(|errand| errand.state == ipc::ErrandState::Open).collect();
                    cx.notify();
                }
                Err(why) => Note::warn("the first mate's errands were not read").field("why", why.as_str()).emit(),
            });
        }));
    }

    /// Read the reminders he asked it for; the wakes it sets itself stay in the Record.
    pub(super) fn read_reminders(&mut self, project: String, port: u16, cx: &mut Context<Self>) {
        let route = format!("/projects/project/{}/first_mate/reminders", crate::link::percent_encoded(&project));
        let read = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            match runtime.block_on(crate::transport::get(port, &route))? {
                (200, bytes) => ipc::decode::<ipc::FirstMateReminders>("FirstMateReminders", &bytes).map_err(|why| why.to_string()),
                (status, bytes) => Err(crate::refusal::Refusal::read("GET", &route, status, &bytes).to_string()),
            }
        });
        self._reminders = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(reminders) => {
                    this.reminders = reminders.reminders.into_iter().filter(|one| one.for_him).collect();
                    cx.notify();
                }
                Err(why) => Note::warn("the first mate's reminders were not read").field("why", why.as_str()).emit(),
            });
        }));
    }

    /// Choose row `at` of the item: its words go in the field, with the caret at their end.
    fn choose(&mut self, item: &Item, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let words = item.answers.get(at).map(|answer| answer.label.to_string()).unwrap_or_default();
        self.chosen = Some(at);
        self.chosen_for = Some(item.id.clone());
        self.reveal.set(true);
        self.refused = None;
        self.field.update(cx, |input, cx| {
            let end = words.encode_utf16().count() as u32;
            input.set_value(words, window, cx);
            // `set_value` leaves the caret at the start; his words go after the option's.
            input.set_cursor_position(gpui_component::input::Position::new(0, end), window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// Send the chosen row: an option as it reads is its choice, changed words or his own are text.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sending {
            return;
        }
        let items = self.items(cx);
        let Some(item) = items.first() else { return };
        let Some(at) = self.chosen.filter(|_| self.chosen_for.as_deref() == Some(item.id.as_str())) else { return };
        let words = self.field.read(cx).value().trim().to_string();
        let choice = item.answers.get(at).filter(|answer| answer.label.as_ref() == words).map(|_| at);
        if choice.is_none() && words.is_empty() {
            return;
        }
        let id = item.id.clone();
        let Some(port) = self.list.upgrade().and_then(|list| list.read(cx).port(cx)) else {
            // A walk: the item is settled here.
            self.settled.push(id);
            self.chosen = None;
            self.focus.focus(window, cx);
            cx.notify();
            return;
        };
        let body = ipc::encode(&ipc::AnswerWaiting {
            session_id: SessionId::carried(self.session.to_string()),
            item_id: id.clone(),
            choice: choice.and_then(|at| u32::try_from(at).ok()),
            text: choice.is_none().then_some(words),
            mode: None,
            fixed: None,
            extras: Default::default(),
        });
        let Ok(body) = body else { return };
        self.sending = true;
        cx.notify();
        let sent = cx.background_executor().spawn(post(port, ANSWER, body));
        cx.spawn_in(window, async move |this, cx| {
            let answer = sent.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.sending = false;
                match answer {
                    Ok(()) => {
                        this.settled.push(id);
                        this.chosen = None;
                        this.focus.focus(window, cx);
                    }
                    Err(why) => this.refused = Some(why.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Later: Fleet moves the item last on the first mate's list and tells it; on mock data it goes last here.
    fn later(&mut self, id: String, cx: &mut Context<Self>) {
        self.chosen = None;
        cx.notify();
        let Some(port) = self.list.upgrade().and_then(|list| list.read(cx).port(cx)) else {
            self.later.retain(|one| *one != id);
            self.later.push(id);
            return;
        };
        let Ok(body) = ipc::encode(&ipc::LaterWaiting { session_id: SessionId::carried(self.session.to_string()), id }) else { return };
        let sent = cx.background_executor().spawn(post(port, LATER, body));
        cx.spawn(async move |this, cx| {
            if let Err(why) = sent.await {
                let _ = this.update(cx, |this, cx| {
                    this.refused = Some(why.into());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// ⌘↵ in the talk box: his words go to the first mate.
    fn say(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.talk.read(cx).value().trim().to_string();
        if words.is_empty() {
            return;
        }
        self.talk.update(cx, |input, cx| input.set_value(String::new(), window, cx));
        crate::drafts::keep(&talk_key(&self.session), "", cx);
        let Some(port) = self.list.upgrade().and_then(|list| list.read(cx).port(cx)) else {
            // The first mate sorts what he says: about the item, it stays in the item's talk; not about it, the plain
            // conversation takes the item's place and the item waits. The mock's asides stand in for its answer.
            let aside = Self::mock(cx).and_then(|mock| mock.asides.into_iter().find(|(starts, _)| words.to_lowercase().contains(&starts.to_lowercase())));
            match aside {
                Some((_, reply)) => {
                    self.plain.push((true, words));
                    self.plain.push((false, reply));
                    self.aside = true;
                }
                None if self.aside => self.plain.push((true, words)),
                None => self.said.push((true, words)),
            }
            cx.notify();
            return;
        };
        // Fleet tells the first mate which item was on screen, and it sorts the words itself (`join_talk`).
        let on_screen = if self.aside(cx) { None } else { self.items(cx).first().map(|item| item.id.clone()) };
        let message = ipc::SendSessionMessage { session_id: SessionId::carried(self.session.to_string()), text: words, attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() };
        let Ok(body) = ipc::encode(&ipc::SendSessionMessageBody { message, aim: None, on_screen }) else { return };
        let sent = cx.background_executor().spawn(post(port, MESSAGE, body));
        cx.spawn(async move |this, cx| {
            if let Err(why) = sent.await {
                let _ = this.update(cx, |this, cx| {
                    this.refused = Some(why.into());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// A digit chooses that row while no box has the keys; Esc leaves for the list.
    fn key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let typing = self.field.read(cx).focus_handle(cx).is_focused(window) || self.talk.read(cx).focus_handle(cx).is_focused(window);
        let stroke = &event.keystroke;
        if stroke.key == "escape" {
            if typing {
                self.focus.focus(window, cx);
            } else if let Some(list) = self.list.upgrade() {
                list.update(cx, |list, cx| list.close_mate(window, cx));
            }
            cx.stop_propagation();
            return;
        }
        if typing || stroke.modifiers.modified() {
            return;
        }
        let Some(digit) = stroke.key.parse::<usize>().ok().filter(|digit| (1..=9).contains(digit)) else { return };
        let items = self.items(cx);
        let Some(item) = items.first() else { return };
        if digit <= item.answers.len() + 1 {
            self.choose(item, digit - 1, window, cx);
            cx.stop_propagation();
        }
    }

    fn render_head(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let tab = |id: &'static str, name: &'static str, which: Tab, cx: &mut Context<Self>| {
            let on = self.tab == which;
            labelled(
                div()
                    .id(id)
                    .px(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_XS))
                    .cursor_pointer()
                    .when(on, |tab| tab.bg(look.color(token::BG_OVERLAY)).text_color(look.color(token::FG_DEFAULT)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))))
                    .when(!on, |tab| tab.text_color(look.color(token::FG_MUTED)).hover(|style| style.text_color(look.color(token::FG_DEFAULT))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if which == Tab::Record && this.tab != Tab::Record {
                            this.open_record(cx);
                        }
                        this.tab = which;
                        cx.notify();
                    }))
                    .child(name),
                Role::Tab,
                name,
            )
        };
        let areas = self.areas(cx);
        let chips = areas.into_iter().enumerate().map(|(at, name)| {
            let on = self.area == at;
            let operator = look.color(token::OPERATOR);
            labelled(
                div()
                    .id(("mate-area", at))
                    .px(look.length(token::SPACE_3))
                    .rounded_full()
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_XS))
                    .cursor_pointer()
                    .when(on, |chip| chip.bg(look.color(token::OPERATOR_MUTED)).text_color(operator).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))))
                    .when(!on, |chip| chip.text_color(look.color(token::FG_SUBTLE)).hover(|style| style.text_color(look.color(token::FG_DEFAULT))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.area = at;
                        cx.notify();
                    }))
                    .child(name.clone()),
                Role::Button,
                name,
            )
        }).collect::<Vec<_>>();
        div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .child(tab("mate-talk", "Talk", Tab::Talk, cx))
            .child(tab("mate-record", "Record", Tab::Record, cx))
            .child(div().flex_1())
            .child(labelled(div().id("mate-areas").flex().gap(look.length(token::SPACE_1)).children(chips), Role::Group, "Areas"))
    }

    fn render_item(&self, item: &Item, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let look = cx.look().clone();
        let operator = look.color(token::OPERATOR);
        let chosen = self.chosen.filter(|_| self.chosen_for.as_deref() == Some(item.id.as_str()));
        let each = px(1.5);
        let rows = item.answers.len() + 1;
        let answer_row = |at: usize, cx: &mut Context<Self>| -> AnyElement {
            let on = chosen == Some(at);
            let own = at == item.answers.len();
            let answer = item.answers.get(at);
            let pick = answer.is_some_and(|answer| answer.pick);
            let name: SharedString = answer.map_or("Your own answer".into(), |answer| answer.label.clone());
            let radio = div()
                .flex_none()
                .size(look.length(token::SPACE_3) + px(2.))
                .rounded_full()
                .border(if on { px(4.) } else { px(1.5) })
                .border_color(if on { operator } else { look.color(token::FG_MUTED) });
            let words: AnyElement = if on {
                labelled(
                    div().id("mate-field").flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).child(Textarea::new(&self.field).appearance(false).aria_label(name.clone())),
                    Role::TextInput,
                    "Your answer",
                )
                .into_any_element()
            } else if own {
                div()
                    .flex_1()
                    .min_w_0()
                    .px(look.length(token::SPACE_2))
                    .py(px(2.))
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_DEFAULT))
                    .bg(look.color(token::BG_SUNKEN))
                    .text_color(look.color(token::FG_SUBTLE))
                    .child(name.clone())
                    .into_any_element()
            } else {
                div().flex_1().min_w_0().text_color(look.color(token::FG_DEFAULT)).child(name.clone()).into_any_element()
            };
            let item_for = Item { id: item.id.clone(), question: item.question.clone(), extra: Extra::default(), answers: item.answers.iter().map(|one| Answer { label: one.label.clone(), pick: one.pick }).collect() };
            let row = div()
                .id(("mate-answer", at))
                .relative()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .px(look.length(token::SPACE_3))
                .py(px(7.))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(if on { look.color(token::OPERATOR_EDGE) } else { look.color(token::BORDER_DEFAULT) })
                .bg(if on { look.color(token::OPERATOR_FAINT) } else { look.color(token::BG_RAISED) })
                .shadow_sm()
                .text_size(look.length(token::TEXT_SM))
                .when(!on, |row| row.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))))
                .when(!on, |row| row.on_click(cx.listener(move |this, _, window, cx| this.choose(&item_for, at, window, cx))))
                .when(pick, |row| {
                    row.child(
                        div()
                            .id(("mate-pick", at))
                            .absolute()
                            .left(-(mate_sprite::width(each) + look.length(token::SPACE_2)))
                            .top(look.length(token::SPACE_2))
                            .tooltip(tip("My pick"))
                            .child(mate_sprite::figure(each, operator)),
                    )
                })
                .when(on, |row| row.child(reveal(self.scroll.clone(), self.reveal.clone())))
                .child(radio)
                .child(words)
                .child(div().flex_none().w(look.length(token::SPACE_6)).flex().justify_end().when(at < 9, |key| key.child(kbd((at + 1).to_string(), &look))));
            labelled(row, Role::RadioButton, if pick { SharedString::from(format!("{name}, my pick")) } else { name }).into_any_element()
        };
        let answers: Vec<AnyElement> = (0..rows).map(|at| answer_row(at, cx)).collect();
        let ready = chosen.is_some() && !(chosen == Some(item.answers.len()) && self.field.read(cx).value().trim().is_empty());
        let send = {
            let button = Btn::new("mate-send", "Send", Weight::Secondary).disabled(!ready).pending(self.sending);
            let button = if ready { button.filled(operator) } else { button };
            labelled(
                button.draw(&look, cx).when(ready, |button| button.on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))).tooltip(tip("Send the chosen answer")),
                Role::Button,
                "Send",
            )
        };
        let id = item.id.clone();
        let later = labelled(
            Btn::new("mate-later", "Later", Weight::Ghost).draw(&look, cx).on_click(cx.listener(move |this, _, _, cx| this.later(id.clone(), cx))).tooltip(tip("Bring this after the rest")),
            Role::Button,
            "Later",
        );
        let about = self.list.upgrade().map(|list| {
            let list = list.read(cx);
            item.extra
                .about
                .iter()
                .filter_map(|id| list.jobs.iter().find(|job| job.id.as_str() == id))
                .map(|job| {
                    let (name, said) = mark_of(job).map(|mark| glyph_of(mark.state, None)).unwrap_or(("circle", SharedString::default()));
                    let hue = mark_of(job).map_or(token::FG_MUTED, |mark| hue_of(mark.state));
                    div()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_XS))
                        .child(glyph(name, look.length(token::TEXT_SM), look.color(hue)))
                        .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(job.title.clone().unwrap_or_default()))
                        .child(div().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).child(SharedString::from(said.to_string())))
                        .into_any_element()
                })
                .collect::<Vec<_>>()
        });
        let _ = window;
        labelled(
            div()
                .id(SharedString::from(format!("mate-item-{}", item.id)))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .children(item.extra.from.clone().map(|from| div().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(from)))
                .child(div().text_size(look.length(token::TEXT_LG)).line_height(look.length(token::LEADING_LG)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(item.question.clone()))
                .children(about.filter(|about| !about.is_empty()).map(|about| div().flex().flex_col().gap(px(2.)).py(look.length(token::SPACE_1)).children(about)))
                .children(item.extra.read.clone().map(|read| div().text_color(look.color(token::FG_MUTED)).child(read)))
                .child(labelled(div().id("mate-answers").mt(look.length(token::SPACE_2)).flex().flex_col().gap(look.length(token::SPACE_1)).children(answers), Role::RadioGroup, "Answers"))
                .child(div().mt(look.length(token::SPACE_2)).flex().items_center().gap(look.length(token::SPACE_2)).child(send).child(div().flex_1()).child(later))
                .children(self.refused.clone().map(|why| div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why))),
            Role::Article,
            item.question.clone(),
        )
        .into_any_element()
    }

    /// The item's talk under it, or the plain conversation in its place; with no item, the plain conversation alone.
    fn render_talk(&self, item: Option<&str>, aside: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (about, plain) = self.talks(item, aside, cx);
        let alone = aside || item.is_none();
        bubbles(&cx.look().clone(), if alone { plain } else { about }, !alone)
    }

    /// The plain conversation in the item's place: the item waiting as one quiet line he presses to go back to it.
    fn render_waiting(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let look = cx.look().clone();
        let heard = format!("Back to: {}", item.question);
        labelled(
            div()
                .id("mate-waiting-item")
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(px(6.))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_MUTED))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.aside = false;
                    this.back_at = Some(plain_replies(&this.thread(cx)));
                    this.focus.focus(window, cx);
                    cx.notify();
                }))
                .tooltip(tip("Back to the item it brought"))
                .child(glyph("corner-up-left", look.length(token::SPACE_3), look.color(token::FG_SUBTLE)))
                .child(div().flex_none().text_color(look.color(token::FG_SUBTLE)).child("Waits"))
                .child(div().flex_1().min_w_0().truncate().child(item.question.clone())),
            Role::Button,
            heard,
        )
        .into_any_element()
    }
}

/// One message between him and the first mate, with the talk Fleet stamped on it: an item's id, or empty for the plain
/// conversation.
#[derive(Clone, Debug)]
struct Said {
    mine: bool,
    words: String,
    talk: Option<String>,
}

/// The first mate's replies in the plain conversation.
fn plain_replies(said: &[Said]) -> usize {
    said.iter().filter(|one| !one.mine && one.talk.as_deref() == Some("")).count()
}

/// The thread split into the talk of `item` and the plain conversation. A reply goes where Fleet stamped it, and one with no
/// stamp stays under the item; his words go with the reply after them, and with the talk on screen (`aside` for the plain
/// one) where none answered yet. Talk of another item, one settled before, is left out.
fn sorted(said: Vec<Said>, item: Option<&str>, aside: bool) -> (Vec<(bool, String)>, Vec<(bool, String)>) {
    let mut joined: Vec<Option<String>> = vec![None; said.len()];
    let mut next = None;
    for (at, one) in said.iter().enumerate().rev() {
        if !one.mine {
            next = Some(one.talk.clone().unwrap_or_else(|| item.unwrap_or_default().to_string()));
        }
        joined[at] = Some(next.clone().unwrap_or_else(|| if aside { String::new() } else { item.unwrap_or_default().to_string() }));
    }
    let (mut about, mut plain) = (Vec::new(), Vec::new());
    for (one, talk) in said.into_iter().zip(joined) {
        match talk.as_deref() {
            Some("") => plain.push((one.mine, one.words)),
            Some(talk) if Some(talk) == item => about.push((one.mine, one.words)),
            _ => {}
        }
    }
    (about, plain)
}

/// Talk as bubbles, his on the right: under a rule where it follows the item, alone where it stands in its place.
fn bubbles(look: &Look, said: Vec<(bool, String)>, ruled: bool) -> impl IntoElement {
    let look = look.clone();
    {
        let bubble = |mine: bool, words: String| {
            div()
                .max_w(gpui::relative(0.78))
                .px(look.length(token::SPACE_3))
                .py(px(6.))
                .rounded(look.length(token::RADIUS_LG))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .when(mine, |one| one.self_end().bg(look.color(token::ACCENT_MUTED)))
                .when(!mine, |one| one.self_start().bg(look.color(token::BG_OVERLAY)))
                .child(words)
        };
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .when(ruled && !said.is_empty(), |talk| talk.pt(look.length(token::SPACE_4)).border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
            .children(said.into_iter().map(|(mine, words)| bubble(mine, words)))
    }
}

impl MateView {

    fn render_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        labelled(
            div()
                .id("mate-talk-box")
                .key_context(crate::keymap::TEXT_BOX)
                .flex()
                .items_end()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_SM))
                .child(div().flex_1().min_w_0().child(Textarea::new(&self.talk).appearance(false).aria_label("Tell the first mate")))
                .child(kbd("⌘↵", &look)),
            Role::TextInput,
            "Tell the first mate",
        )
    }

    fn render_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let heading = |name: &'static str| div().mt(look.length(token::SPACE_3)).mb(look.length(token::SPACE_1)).text_size(look.length(token::TEXT_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_MUTED)).child(name);
        let (errands, reminders) = match Self::mock(cx) {
            Some(mock) => (mock.errands, mock.reminders),
            None => (self.errands.iter().map(|errand| errand.words.clone()).collect(), self.reminders.iter().map(|one| (reminded_at(one), one.words.clone())).collect()),
        };
        let switches = self.contract(cx).map(|contract| contract.switches).unwrap_or_default();
        let named = |name: ipc::FirstMateSwitchName| match name {
            ipc::FirstMateSwitchName::AnswerSimpleAsks => "Answer simple asks",
            ipc::FirstMateSwitchName::NudgeStuckJobs => "Nudge stuck Jobs",
            ipc::FirstMateSwitchName::FoldDuplicateWork => "Fold duplicate work",
        };
        let mode = |mode: ipc::FirstMateSwitchMode| match mode {
            ipc::FirstMateSwitchMode::Off => "Off",
            ipc::FirstMateSwitchMode::Trial => "Try",
            ipc::FirstMateSwitchMode::Acting => "On",
        };
        labelled(
            div()
                .id("mate-rail")
                .flex_none()
                .w(look.length(token::SPACE_12) * 5.)
                .h_full()
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_2))
                .border_l(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_XS))
                .when(!errands.is_empty() || !reminders.is_empty(), |rail| {
                    rail.child(heading("Errands"))
                        .children(errands.into_iter().map(|words| div().py(px(3.)).text_color(look.color(token::FG_MUTED)).child(words)))
                        // What he asked to be reminded of stands with the errands he handed it, each with its time.
                        .children(reminders.into_iter().map(|(when, words)| {
                            div()
                                .flex()
                                .gap(look.length(token::SPACE_2))
                                .py(px(3.))
                                .child(div().flex_none().text_color(look.color(token::FG_SUBTLE)).child(when))
                                .child(div().flex_1().min_w_0().text_color(look.color(token::FG_MUTED)).child(words))
                        }))
                })
                .when(!switches.is_empty(), |rail| {
                    rail.child(heading("Does on its own")).children(switches.into_iter().map(|switch| {
                        div()
                            .flex()
                            .py(px(3.))
                            .child(div().flex_1().min_w_0().child(named(switch.name)))
                            .child(div().flex_none().w(look.length(token::SPACE_8)).text_color(look.color(token::FG_SUBTLE)).text_right().child(mode(switch.mode)))
                    }))
                }),
            Role::Region,
            "Errands and what it does on its own",
        )
    }
}

/// When a reminder comes, as the rail says it: a daily one's time, else its next wake in local time, with the day where it
/// is not today.
fn reminded_at(one: &ipc::FirstMateReminder) -> String {
    if let Some(at) = one.daily_at.as_ref().filter(|_| one.daily) {
        return format!("Daily {at}");
    }
    match chrono::DateTime::parse_from_rfc3339(&one.next_at) {
        Ok(at) => {
            let at = at.with_timezone(&chrono::Local);
            if at.date_naive() == chrono::Local::now().date_naive() { at.format("%H:%M").to_string() } else { at.format("%a %H:%M").to_string() }
        }
        Err(_) => one.next_at.clone(),
    }
}

/// An answer posted to Fleet, or its refusal in Fleet's words.
pub(super) async fn post(port: u16, route: &'static str, body: String) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
    match runtime.block_on(crate::transport::post(port, route, body))? {
        (status, _) if (200..300).contains(&status) => Ok(()),
        (status, bytes) => Err(crate::refusal::Refusal::read("POST", route, status, &bytes).to_string()),
    }
}

impl Render for MateView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let items = self.items(cx);
        let aside = self.aside(cx);
        let head = self.render_head(cx);
        let body: AnyElement = match (self.tab, items.first()) {
            (Tab::Talk, Some(item)) if aside => self.render_waiting(item, cx),
            (Tab::Talk, Some(item)) => self.render_item(item, window, cx),
            (Tab::Record, _) => self.render_record(cx),
            _ => div().into_any_element(),
        };
        let next = items.get(1).map(|next| {
            div()
                .flex()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_SUBTLE))
                .child("Next")
                .child(div().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).child(next.question.clone()))
        });
        let talk = self.render_talk(items.first().map(|item| item.id.as_str()), aside, cx);
        let talk_box = self.render_box(cx);
        let rail = self.render_rail(cx);
        labelled(
            div()
                .id("first-mate")
                .key_context("first-mate")
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::key))
                .size_full()
                .flex()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_BASE))
                .child(
                    div()
                        .id("mate-main")
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_4))
                        .pl(look.length(token::SPACE_8))
                        .pr(look.length(token::SPACE_6))
                        .py(look.length(token::SPACE_4))
                        .child(head)
                        // The item and its talk scroll; the talk box stays at the foot, as a Job's message box does.
                        .child(
                            div()
                                .id("mate-scroll")
                                .track_scroll(&self.scroll)
                                // The pixel first mate stands in the margin left of the pick; the scroll would clip it there.
                                .ml(-look.length(token::SPACE_8))
                                .pl(look.length(token::SPACE_8))
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .gap(look.length(token::SPACE_4))
                                .overflow_y_scroll()
                                .child(body)
                                .when(self.tab == Tab::Talk && !aside, |main| main.children(next))
                                .when(self.tab == Tab::Talk, |main| main.child(talk)),
                        )
                        .when(self.tab == Tab::Talk, |main| main.child(div().flex_none().child(talk_box))),
                )
                .child(rail),
            Role::Region,
            "First mate",
        )
    }
}

impl JobsList {
    /// The first mate of the project the list is on: its session where Fleet hosts one.
    pub(crate) fn mate_session(&self) -> Option<&SessionRecord> {
        let project = self.project.as_deref()?;
        self.mates.iter().find(|one| one.state == SessionState::Live && one.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()) == Some(project))
    }

    /// The first mate's view standing in the right column, where no Job was opened since it opened.
    pub(crate) fn mate_view(&self) -> Option<Entity<MateView>> {
        self.mate.as_ref().filter(|(_, at)| *at == self.picks).map(|(view, _)| view.clone())
    }

    /// ⌘0 or a press on its row: the first mate opens where a Job opens, with the keys on it.
    pub(crate) fn open_mate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.mate_session().map(|one| SharedString::from(one.id.as_str().to_string())) else { return };
        self.board = None;
        let me = cx.entity();
        let view = match self.mate.take().filter(|(view, _)| view.read(cx).session == session) {
            Some((view, _)) => view,
            None => cx.new(|cx| MateView::new(&me, session, window, cx)),
        };
        if let (Some(project), Some(port)) = (self.project.clone(), self.port(cx)) {
            view.update(cx, |view, cx| {
                view.read_contract(project.clone(), port, cx);
                view.read_errands(project.clone(), port, cx);
                view.read_reminders(project, port, cx);
            });
        }
        let keys = view.read(cx).focus().clone();
        self.mate = Some((view, self.picks));
        window.focus(&keys, cx);
        cx.notify();
    }

    /// Esc on the first mate: the keys go back to the list.
    pub(super) fn close_mate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mate = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The first mate's row over the list: its glyph and name in its colour, a dot while it holds something for him, and ⌘0.
    pub(super) fn render_mate_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(mate) = self.mate_session() else { return self.render_mate_off(cx) };
        let look = cx.look().clone();
        // Past its daily cap it runs and acts on nothing: the row is grey, and still opens it.
        let capped = self.mate_capped.is_some();
        let operator = look.color(token::OPERATOR);
        let open = self.mate_view().is_some();
        let waiting = !mate.waiting_for.is_empty();
        let name: SharedString = cx.try_global::<MockMate>().and_then(|mock| mock.contract.clone()).map(|contract| contract.name).or_else(|| mate.title.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| "First mate".to_string()).into();
        let key = crate::keymap::shown("select_first_mate");
        let row = div()
            .id("first-mate-row")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if capped { look.color(token::BORDER_SUBTLE) } else { look.color(token::OPERATOR_EDGE) })
            .when(!capped, |row| row.bg(if open { look.color(token::OPERATOR_MUTED) } else { look.color(token::OPERATOR_FAINT) }))
            .when(capped && open, |row| row.bg(look.color(token::BG_HOVER)))
            .cursor_pointer()
            .hover({
                let over = look.color(if capped { token::BG_HOVER } else { token::OPERATOR_MUTED });
                move |style| style.bg(over)
            })
            .on_click(cx.listener(|this, _, window, cx| this.open_mate(window, cx)))
            .child(glyph("bot", look.length(token::TEXT_SM), if capped { look.color(token::FG_SUBTLE) } else { operator }))
            .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(if capped { look.color(token::FG_SUBTLE) } else { operator }).child(name.clone()))
            .when(capped, |row| {
                row.child(
                    labelled(
                        div().id("first-mate-capped").flex_none().child(glyph("gauge", look.length(token::SPACE_4), look.color(token::FG_SUBTLE))).tooltip(tip("Past today's token cap. Jobs ask you directly until midnight")),
                        Role::Image,
                        "Past today's token cap",
                    ),
                )
            })
            .when(waiting, |row| {
                row.child(
                    labelled(
                        div().id("first-mate-waiting").flex_none().size(px(7.)).rounded_full().bg(look.color(token::STATUS_AWAITING_REVIEW)).tooltip(tip("Something waits on you")),
                        Role::Image,
                        "Something waits on you",
                    ),
                )
            })
            .child(kbd(key, &look));
        Some(div().px(look.length(token::SPACE_3)).pt(look.length(token::SPACE_2)).child(labelled(row, Role::Button, name)).into_any_element())
    }

    /// The row of a first mate switched off: Fleet ended its session, so the row stays grey and a press opens its settings.
    fn render_mate_off(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let project = self.project.as_deref()?;
        self.mates.iter().find(|one| one.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()) == Some(project))?;
        let look = cx.look().clone();
        let said = "First mate, off";
        let row = div()
            .id("first-mate-row")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .tooltip(tip("Off. Press to switch it on in Settings"))
            .on_click(cx.listener(|_, _, _, cx| match cx.try_global::<crate::titlebar::AskedSink>().cloned() {
                Some(sink) => (sink.0)(&crate::titlebar::Asked::SettingsPage("project:first-mate"), cx),
                None => Note::info("the first mate's settings were left to nobody").emit(),
            }))
            .child(glyph("bot", look.length(token::TEXT_SM), look.color(token::FG_SUBTLE)))
            .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("First mate"))
            .child(glyph("power-off", look.length(token::SPACE_4), look.color(token::FG_SUBTLE)));
        Some(div().px(look.length(token::SPACE_3)).pt(look.length(token::SPACE_2)).child(labelled(row, Role::Button, said)).into_any_element())
    }
}

/// The walk's first mate: what Fleet does not serve yet, for scenario `first-mate`, and nothing for any other.
pub(crate) fn begin_mock(scenario: &str, cx: &mut App) {
    if !matches!(scenario, "first-mate" | "leads") {
        if cx.has_global::<MockMate>() {
            cx.remove_global::<MockMate>();
        }
        return;
    }
    use ipc::{FirstMateSwitch as Switch, FirstMateSwitchMode as Mode, FirstMateSwitchName as Name};
    use ipc::FirstMateActOutcome::{Done, Refused};
    let clash = Extra {
        from: Some("Both write merge_strip.rs".into()),
        read: Some("The chip is ready and the thread rows are not. The chip lands today; the thread rows lose half a day to rebase.".into()),
        about: vec!["mock-01".into(), "mock-03".into()],
        area: Some("Bridge".into()),
    };
    let switch = Extra { from: Some("Ten days on Try, none undone".into()), read: None, about: Vec::new(), area: None };
    cx.set_global(MockMate {
        extras: HashMap::from([("mate-clash".to_string(), clash), ("mate-switch".to_string(), switch)]),
        errands: vec!["Hold #4258 until #4256 lands".into(), "Close stale branches, Fridays".into()],
        reminders: vec![("14:00".into(), "Check the Pocket build on the phone".into())],
        areas: vec!["Bridge".into(), "Fleet".into(), "Pocket".into(), "Docs".into()],
        contract: Some(ipc::FirstMateContract {
            project: "armada".into(),
            on: true,
            switches: vec![
                Switch { name: Name::AnswerSimpleAsks, mode: Mode::Trial },
                Switch { name: Name::NudgeStuckJobs, mode: Mode::Acting },
                Switch { name: Name::FoldDuplicateWork, mode: Mode::Off },
            ],
            ..Default::default()
        }),
        talk: (
            "mate-clash".into(),
            vec![
                (true, "Does the thread rows Job have to redo much?".into()),
                (false, "I asked it. Its row code changes in three places, about half a day.".into()),
            ],
        ),
        asides: vec![("pocket".into(), "Not yet. The Pocket sign-in Job is on its second try; I nudged it ten minutes ago.".into())],
        acts: vec![
            act("m7", "2026-11-11T18:00:00Z", "set_hold", None, "Nothing lands on Bridge until the toast pile is in", Done, None, true),
            act("m6", "2026-11-12T07:30:00Z", "tell_session", Some("mock-15"), "Rebase on main", Refused, Some("That Job has ended"), false),
            act("m5", "2026-11-12T08:10:00Z", "start_another_session", Some("mock-05"), "Pocket sign-in on the phone", Done, None, false),
            act("m1", "2026-11-12T10:15:00Z", "approve", Some("mock-02"), "", Done, None, false),
            act("m2", "2026-11-12T10:42:00Z", "tell_session", Some("mock-06"), "Leave the notices on the merge line; the clash is settled.", Done, None, false),
            act("m3", "2026-11-12T11:03:00Z", "pause_session", Some("mock-04"), "", Done, None, false),
            act("m4", "2026-11-12T11:40:00Z", "lift_hold", None, "Hold #4258 until #4256 lands", Done, None, false),
            ipc::FirstMateAct { detail: Some("07:30".into()), ..act("m9", "2026-11-12T11:50:00Z", "set_reminder", None, "Read the nightly build", Done, None, false) },
            ipc::FirstMateAct { detail: Some("queued".into()), ..act("m8", "2026-11-12T12:05:00Z", "settle_start", Some("mock-03"), "Queued past the cap of 4, Push relay", Done, None, false) },
        ],
        seen: Some("2026-11-12T09:00:00Z".into()),
        catch_up: Some("Two landed and nothing failed. One thing waits on you: the merge line clash.".into()),
        notes: vec![
            note("n1", "The toast covers the message box", Some(ipc::NoteOutcome::Job { session_id: "mock-06".into() }), false),
            note("n2", "Settings rows sit too close", Some(ipc::NoteOutcome::Issue { reference: "armada-b71c".into() }), false),
            note("n3", "Pin numbers skip after a done note", Some(ipc::NoteOutcome::Dropped { reason: "Fixed by #4250".into() }), false),
            note("n4", "The merge line chip flickers", None, false),
        ],
    });
}

/// One act of the walk's record.
#[allow(clippy::too_many_arguments)]
fn act(id: &str, at: &str, operation: &str, job: Option<&str>, words: &str, outcome: ipc::FirstMateActOutcome, why: Option<&str>, undone: bool) -> ipc::FirstMateAct {
    ipc::FirstMateAct {
        id: id.into(),
        project: "armada".into(),
        at: at.into(),
        operation: operation.into(),
        job: job.map(str::to_string),
        words: words.into(),
        outcome,
        why: why.map(str::to_string),
        undone_at: undone.then(|| "2026-11-11T19:00:00Z".to_string()),
        detail: None,
    }
}

/// One note of the walk's, as Armada's first mate settled it.
fn note(id: &str, title: &str, outcome: Option<ipc::NoteOutcome>, lapsed: bool) -> ipc::FirstMateNote {
    ipc::FirstMateNote {
        id: id.into(),
        kind: ipc::NoteKind::Annotation,
        title: title.into(),
        words: String::new(),
        session_id: String::new(),
        job_title: String::new(),
        project: Some("armada".into()),
        held_at: "2026-11-12T08:30:00Z".into(),
        lapsed_at: lapsed.then(|| "2026-11-12T08:45:00Z".into()),
        settled: outcome.map(|outcome| ipc::NoteSettled { outcome, at: "2026-11-12T08:35:00Z".into(), by: crate::mock::FIRST_MATE.into() }),
    }
}

/// Scrolls the item the least that shows the row this fills, once, then lets go of the request (as Settings' `reveal`).
fn reveal(scroll: gpui::ScrollHandle, pending: std::rc::Rc<std::cell::Cell<bool>>) -> impl IntoElement {
    gpui::canvas(
        move |bounds, window, _| {
            let view = scroll.bounds();
            if !pending.get() || view.size.height == Pixels::ZERO {
                return;
            }
            pending.set(false);
            let mut by = Pixels::ZERO;
            if bounds.bottom() > view.bottom() {
                by = bounds.bottom() - view.bottom();
            }
            if bounds.top() - by < view.top() {
                by = bounds.top() - view.top();
            }
            if by == Pixels::ZERO {
                return;
            }
            let offset = scroll.offset();
            scroll.set_offset(gpui::point(offset.x, (offset.y - by).max(-scroll.max_offset().y).min(Pixels::ZERO)));
            window.refresh();
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(mine: bool, words: &str, talk: Option<&str>) -> Said {
        Said { mine, words: words.into(), talk: talk.map(str::to_string) }
    }

    #[test]
    fn each_reply_goes_to_the_talk_fleet_stamped_and_his_words_follow_the_reply_after_them() {
        let thread = vec![
            said(false, "old item", Some("settled")),
            said(true, "how long is the rebase", None),
            said(false, "half a day", Some("clash")),
            said(true, "is pocket sign-in done", None),
            said(false, "not yet", Some("")),
            said(false, "untagged", None),
            said(true, "waiting on a reply", None),
        ];
        let (about, plain) = sorted(thread.clone(), Some("clash"), false);
        let words = |talk: &[(bool, String)]| talk.iter().map(|(_, words)| words.clone()).collect::<Vec<_>>();
        assert_eq!(words(&about), ["how long is the rebase", "half a day", "untagged", "waiting on a reply"]);
        assert_eq!(words(&plain), ["is pocket sign-in done", "not yet"]);
        let (_, plain) = sorted(thread.clone(), Some("clash"), true);
        assert_eq!(words(&plain).last().map(String::as_str), Some("waiting on a reply"));
        assert_eq!(plain_replies(&thread), 1);
    }
}
