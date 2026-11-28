//! To review: everything waiting on him across the Jobs, in one list he answers in place (`list_to_review`,
//! `crates/ipc/src/to_review.rs`). It takes Needs you's place: a heading for each sub project's goal, a feature under it,
//! then Neither, and each item drawn whole with what answers it, so no Job has to be opened.
//!
//! **Mock first.** The walk `to-review` draws it on [`mock::review`] in the Cockpit's right side; the live list, its
//! answers sent to Fleet, and the other places that draw Needs you wait on his approval of the look.
//!
//! Keys are the `call` scope's, as on the Operator's page: ↓ ↑ or j k move between items, Enter or A answers the item with
//! the keys with its pick, 1 to 9 answer it with that option or take, Tab reaches each press inside it, and Esc gives the
//! keys back to the list, then to where the host says.

pub mod mock;

use std::collections::HashMap;
use std::rc::Rc;

use chrono::{DateTime, Local, Utc};
use gpui::{div, list, prelude::*, px, AnyElement, Context, Div, EventEmitter, FocusHandle, FontWeight, ListAlignment, ListState, Role, SharedString, Window};
use ipc::{NeedsYouAct, PartContent, SessionFeature, SessionId, ToReview, ToReviewAnswer, ToReviewHead, ToReviewItem, ToReviewKind};

use crate::keymap::Act;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look, Token};
use crate::operator::face::Kind;
use crate::operator::view::{press, pressed, Weight};
use crate::titlebar::parts::{glyph, sans, tip};
use crate::to_review_form::{item_form, pick_mark, FormAct, OnForm};

/// What he answered an item with, for the host to send as the item's `answer` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// An option, by its label: `answer_waiting`, `operator_answer`, or a take's option.
    Chose(String),
    Approve,
    AskForChanges,
    /// A branch to try, as `answer_ready_to_try` takes it.
    Tried { branch: String, good: bool },
    /// A button of the item's form, by its action's id.
    Pressed(String),
}

/// An item was answered here. It has left the list already. The live host sends it; the walk's has none to send to.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct Answered {
    pub job: SessionId,
    pub item: String,
    pub answer: ToReviewAnswer,
    pub reply: Reply,
}

/// One line of the list: a group's heading, a feature's under a sub project, or an item.
#[derive(Clone, Debug, PartialEq)]
enum Entry {
    Head(usize),
    Feature(SessionFeature),
    Item { group: usize, at: usize, nested: bool },
}

/// One press an item offers: its label, what it costs in its tooltip, whose pick it is, and what it answers.
struct Offer {
    label: String,
    cost: Option<String>,
    pick: Option<&'static str>,
    reply: Reply,
}

/// An item's own key: its Job and its row, as two Jobs may each have a row of one id.
fn key_of(item: &ToReviewItem) -> String {
    format!("{}|{}", item.job.id.as_str(), item.row.id)
}

/// The lines in order. Fleet groups by sub project, then feature, then Neither; inside a sub project the items stand under
/// the first feature their Job writes to, in the library's order, and a Job writing to none stands last with no heading.
fn entries(review: &ToReview) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (group, held) in review.groups.iter().enumerate() {
        if held.items.is_empty() {
            continue;
        }
        entries.push(Entry::Head(group));
        if !matches!(held.head, ToReviewHead::SubProject(_)) {
            entries.extend((0..held.items.len()).map(|at| Entry::Item { group, at, nested: false }));
            continue;
        }
        let mut features: Vec<Option<&SessionFeature>> = Vec::new();
        for item in &held.items {
            let first = item.features.first();
            if !features.iter().any(|seen| seen.map(|one| &one.slug) == first.map(|one| &one.slug)) {
                features.push(first);
            }
        }
        features.sort_by_key(|feature| feature.map_or((1, 0, 0), |one| (0, one.area_place, one.place)));
        for feature in features {
            let slug = feature.map(|one| one.slug.as_str());
            entries.extend(feature.map(|one| Entry::Feature(one.clone())));
            let under = held.items.iter().enumerate().filter(|(_, item)| item.features.first().map(|one| one.slug.as_str()) == slug);
            entries.extend(under.map(|(at, _)| Entry::Item { group, at, nested: slug.is_some() }));
        }
    }
    entries
}

const REVIEW: (Token, Token) = (token::STATUS_AWAITING_REVIEW, token::STATUS_AWAITING_REVIEW_BG);
const WALK: (Token, Token) = (token::ACCENT_HOVER, token::ACCENT_MUTED);
const PULL: (Token, Token) = (token::STATUS_REJECTED, token::STATUS_REJECTED_BG);

const fn kind(word: &'static str, glyph: &'static str, (hue, ground): (Token, Token)) -> Kind {
    Kind { word, glyph, hue, ground }
}

/// An item's chip: the words, glyph and hue the Operator's page gives the same kind.
fn kind_of(item: &ToReviewItem) -> Kind {
    match item.kind {
        ToReviewKind::Plan => kind("Plan", "list-checks", REVIEW),
        ToReviewKind::Sketch => kind("Sketch", "pencil-ruler", REVIEW),
        ToReviewKind::Document => kind("Document", "file-text", REVIEW),
        ToReviewKind::Draft => kind("Draft", "file-pen-line", REVIEW),
        ToReviewKind::ReadyToTry => kind("Ready to try", "bell-ring", REVIEW),
        ToReviewKind::Clash => kind("Write clash", "swords", REVIEW),
        ToReviewKind::GoalMet => kind("Goal met?", "circle-check", REVIEW),
        ToReviewKind::Question => crate::operator::face::QUESTION,
        ToReviewKind::ToDo => kind("To do", "square-check-big", REVIEW),
        ToReviewKind::Walk => kind("Walk", "eye", WALK),
        ToReviewKind::Command => kind("Command", "terminal", REVIEW),
        ToReviewKind::PullRequest => kind("Pull request", "git-pull-request", PULL),
        ToReviewKind::Restart => kind("Restart", "rotate-cw", REVIEW),
        ToReviewKind::Done => kind("Done", "circle-check", REVIEW),
    }
}

/// What an item offers, in order. Its pick is the Operator's read, else the option its Job marked, else on an Operator's
/// card its first.
fn offers(item: &ToReviewItem) -> Vec<Offer> {
    let offer = |label: &str, cost: &str, pick: Option<&'static str>, reply: Reply| Offer { label: label.into(), cost: Some(cost.into()).filter(|cost: &String| !cost.is_empty()), pick, reply };
    match &item.answer {
        ToReviewAnswer::AnswerReadyToTry { cards } => cards
            .iter()
            .flat_map(|card| {
                [
                    offer("Looks good", "It works as the Job says", None, Reply::Tried { branch: card.branch.clone(), good: true }),
                    offer("Needs rework", "Send the Job what is wrong", None, Reply::Tried { branch: card.branch.clone(), good: false }),
                ]
            })
            .collect(),
        ToReviewAnswer::AnswerItems => vec![offer("Approve", "The Job goes on", None, Reply::Approve), offer("Ask for changes", "Send it back with a note", None, Reply::AskForChanges)],
        ToReviewAnswer::DoneWaiting => vec![offer("Done", "Tell the Job you did it", None, Reply::Chose("Done".into()))],
        ToReviewAnswer::BeginSession { .. } => vec![offer("Start", "The Job starts now", None, Reply::Chose("Start".into()))],
        ToReviewAnswer::DismissWaiting => vec![offer("Put away", "", None, Reply::Chose("Put away".into()))],
        ToReviewAnswer::Press => Vec::new(),
        ToReviewAnswer::AnswerWaiting | ToReviewAnswer::OperatorAnswer { .. } => {
            let NeedsYouAct::Answer { options, .. } = &item.row.act else { return Vec::new() };
            let card = matches!(item.answer, ToReviewAnswer::OperatorAnswer { .. });
            let read = item.operator_read.as_ref().map(|read| read.pick.as_str());
            let jobs = options.iter().position(|option| pick_mark(&option.label).1);
            options
                .iter()
                .enumerate()
                .map(|(at, option)| {
                    let (label, _) = pick_mark(&option.label);
                    let pick = match (read, jobs) {
                        (Some(read), _) => (read == label).then_some("My pick"),
                        (None, Some(jobs)) => (jobs == at).then_some("Job's pick"),
                        (None, None) => (card && at == 0).then_some("My pick"),
                    };
                    offer(label, option.description.as_deref().unwrap_or_default(), pick, Reply::Chose(label.to_string()))
                })
                .collect()
        }
    }
}

/// The takes of an item's form, where its form is takes: they stand in place of its options.
fn takes_of(item: &ToReviewItem) -> Option<&[ipc::PartTake]> {
    match &item.form.as_ref()?.part.content {
        PartContent::Takes { takes, .. } => Some(takes),
        _ => None,
    }
}

/// How long ago, as the list says it.
fn ago(at: &str, now: DateTime<Utc>) -> String {
    let Ok(then) = DateTime::parse_from_rfc3339(at) else { return String::new() };
    match (now - then.with_timezone(&Utc)).num_minutes().max(0) {
        0 => "just now".into(),
        minutes @ 1..=59 => format!("{minutes} min ago"),
        minutes @ 60..=1439 => format!("{} h ago", minutes / 60),
        minutes => format!("{} d ago", minutes / 1440),
    }
}

pub struct ToReviewList {
    review: ToReview,
    entries: Vec<Entry>,
    state: ListState,
    /// The item with the keys, by [`key_of`].
    selected: Option<String>,
    pub focus: FocusHandle,
    /// A kept handle for each take of an item whose form is takes, by item.
    takes: HashMap<String, Vec<FocusHandle>>,
    /// Where Esc from the list sends the keys.
    leave: Option<FocusHandle>,
}

impl EventEmitter<Answered> for ToReviewList {}

impl ToReviewList {
    pub fn new(review: ToReview, cx: &mut Context<Self>) -> Self {
        let mut this = ToReviewList { review, entries: Vec::new(), state: ListState::new(0, ListAlignment::Top, px(400.)), selected: None, focus: cx.focus_handle(), takes: HashMap::new(), leave: None };
        this.rebuild(cx);
        this.state.reset(this.entries.len());
        this.selected = this.order().first().map(|(_, key)| key.clone());
        this
    }

    pub fn mock(cx: &mut Context<Self>) -> Self {
        ToReviewList::new(mock::review(), cx)
    }

    /// Esc on the list gives the keys to this handle.
    pub fn leave_to(&mut self, handle: FocusHandle) {
        self.leave = Some(handle);
    }

    /// The lines again from the list, and a kept handle for each take. The list state is the caller's to change.
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.entries = entries(&self.review);
        for item in self.review.groups.iter().flat_map(|group| &group.items) {
            if let Some(takes) = takes_of(item) {
                let handles = self.takes.entry(key_of(item)).or_default();
                handles.resize_with(takes.len(), || cx.focus_handle());
            }
        }
    }

    /// The items in the order they are drawn: each one's line and key.
    fn order(&self) -> Vec<(usize, String)> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(line, entry)| match entry {
                Entry::Item { group, at, .. } => Some((line, key_of(&self.review.groups[*group].items[*at]))),
                _ => None,
            })
            .collect()
    }

    fn find(&self, key: &str) -> Option<(usize, usize)> {
        self.review.groups.iter().enumerate().find_map(|(group, held)| held.items.iter().position(|item| key_of(item) == key).map(|at| (group, at)))
    }

    fn selected_item(&self) -> Option<&ToReviewItem> {
        let (group, at) = self.find(self.selected.as_deref()?)?;
        Some(&self.review.groups[group].items[at])
    }

    fn select(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.find(key).is_none() {
            return;
        }
        self.selected = Some(key.to_string());
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// ↓ or ↑: the next or the last item takes the keys, scrolled into sight.
    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let order = self.order();
        if order.is_empty() {
            return;
        }
        let at = self.selected.as_ref().and_then(|key| order.iter().position(|(_, one)| one == key));
        let to = at.map_or(0, |at| (at as isize + by).clamp(0, order.len() as isize - 1) as usize);
        if Some(to) != at {
            crate::ui_sounds::moved();
        }
        self.selected = Some(order[to].1.clone());
        self.state.scroll_to_reveal_item(order[to].0);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Answer an item: it leaves the list at once, and the next item takes the keys.
    fn answer(&mut self, key: &str, reply: Reply, window: &mut Window, cx: &mut Context<Self>) {
        let Some((group, at)) = self.find(key) else { return };
        let order = self.order();
        let place = order.iter().position(|(_, one)| one == key).unwrap_or(0);
        let (line, before) = (order.get(place).map_or(0, |(line, _)| *line), self.entries.len());
        let next = order.get(place + 1).or_else(|| place.checked_sub(1).and_then(|before| order.get(before))).map(|(_, one)| one.clone());
        let item = self.review.groups[group].items.remove(at);
        if self.review.groups[group].items.is_empty() {
            self.review.groups.remove(group);
        }
        self.takes.remove(key);
        cx.emit(Answered { job: item.job.id.clone(), item: item.row.id.clone(), answer: item.answer.clone(), reply });
        self.rebuild(cx);
        // The item's line goes, and with it a feature's or a group's heading it leaves empty: those stand just above it.
        let gone = before - self.entries.len();
        self.state.splice((line + 1 - gone)..(line + 1), 0);
        if let Some(line) = next.as_ref().and_then(|next| self.order().into_iter().find(|(_, one)| one == next)).map(|(line, _)| line) {
            self.state.scroll_to_reveal_item(line);
        }
        self.selected = next;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Enter or A: the item with the keys, answered with its pick, else its first.
    fn answer_pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item() else { return };
        let key = key_of(item);
        if let Some(takes) = takes_of(item) {
            let at = takes.iter().position(|take| pick_mark(&take.title).1).unwrap_or(0);
            if let Some(take) = takes.get(at) {
                let take = take.id.clone();
                return self.form_act(&key, FormAct::Pick { take }, window, cx);
            }
        }
        let offers = offers(item);
        if let Some(offer) = offers.iter().find(|offer| offer.pick.is_some()).or(offers.first()) {
            let reply = offer.reply.clone();
            self.answer(&key, reply, window, cx);
        }
    }

    /// 1 to 9: the option or take in that place, on the item with the keys.
    fn digit(&mut self, digit: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item() else { return };
        let Some(at) = digit.checked_sub(1) else { return };
        let key = key_of(item);
        if let Some(takes) = takes_of(item) {
            if let Some(take) = takes.get(at) {
                let take = take.id.clone();
                self.form_act(&key, FormAct::Pick { take }, window, cx);
            }
            return;
        }
        if let Some(offer) = offers(item).into_iter().nth(at) {
            self.answer(&key, offer.reply, window, cx);
        }
    }

    /// A press on an item's form. A take answers with the option of its title, else the option in its place.
    fn form_act(&mut self, key: &str, act: FormAct, window: &mut Window, cx: &mut Context<Self>) {
        let Some((group, at)) = self.find(key) else { return };
        let item = &self.review.groups[group].items[at];
        match act {
            FormAct::Pick { take } => {
                let Some(takes) = takes_of(item) else { return };
                let Some(place) = takes.iter().position(|one| one.id == take) else { return };
                let (title, _) = pick_mark(&takes[place].title);
                let offers = offers(item);
                let label = offers.iter().find(|offer| offer.label == title).or_else(|| offers.get(place)).map_or_else(|| title.to_string(), |offer| offer.label.clone());
                self.answer(key, Reply::Chose(label), window, cx);
            }
            FormAct::Press { action } => self.answer(key, Reply::Pressed(action), window, cx),
            // The page opens in the reader; the mock has none to open.
            FormAct::OpenPage { .. } => {}
        }
    }

    fn on_act(&mut self, act: &Act, window: &mut Window, cx: &mut Context<Self>) {
        match act.id {
            // The registry's slots are j, k, ↓, ↑: even slots go down.
            "call_move_focus" => self.step(if act.slot % 2 == 0 { 1 } else { -1 }, window, cx),
            // A press with the keys takes Enter itself, as a click: gpui runs the binding first, so it is handed on.
            "call_send" if !self.focus.is_focused(window) => cx.propagate(),
            "call_send" | "call_yes" => self.answer_pick(window, cx),
            "call_pick" => self.digit(act.digit.unwrap_or(0) as usize, window, cx),
            "close" if !self.focus.is_focused(window) => window.focus(&self.focus, cx),
            "close" => match self.leave.clone() {
                Some(leave) => window.focus(&leave, cx),
                None => cx.propagate(),
            },
            _ => cx.propagate(),
        }
    }

    fn form_press(&self, key: &str, cx: &Context<Self>) -> OnForm {
        let (list, key) = (cx.entity().downgrade(), key.to_string());
        Rc::new(move |act, window, cx| {
            let _ = list.update(cx, |list, cx| list.form_act(&key, act, window, cx));
        })
    }

    fn line(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let look = cx.look().clone();
        let line = match self.entries.get(ix).cloned() {
            Some(Entry::Head(group)) => self.head(group, ix == 0, &look),
            Some(Entry::Feature(feature)) => feature_head(&feature, &look),
            Some(Entry::Item { group, at, nested }) => self.item_card(group, at, nested, window, &look, cx),
            None => return div().into_any_element(),
        };
        // The list measures each line by its own box, so a line's margins stand inside one that fills the width.
        div().w_full().flex().flex_col().child(line).into_any_element()
    }

    /// A group's heading: a band with weight, the sub project's goal with its name in a chip, a feature, or Neither.
    fn head(&self, group: usize, first: bool, look: &Look) -> AnyElement {
        let (mark, ink, ground, title, aside) = match &self.review.groups[group].head {
            ToReviewHead::SubProject(sub) => ("boxes", look.color(token::ACCENT), look.color(token::ACCENT_FAINT), sub.goal.clone(), Some((sub.name.clone(), "Sub project"))),
            ToReviewHead::Feature(feature) => ("layers", look.color(token::ASK_FEATURES), look.color(token::BG_OVERLAY), feature.title.clone(), Some((feature.area_title.clone(), "Area"))),
            ToReviewHead::Neither => ("circle-dashed", look.color(token::FG_MUTED), look.color(token::BG_OVERLAY), "Neither".to_string(), None),
        };
        let aside = aside.map(|(name, what)| {
            div()
                .id(SharedString::from(format!("review-head-aside-{group}")))
                .flex_none()
                .flex()
                .items_center()
                .h(look.length(token::H_BADGE))
                .px(look.length(token::SPACE_2))
                .rounded_full()
                .bg(look.color(token::BG_RAISED))
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(ink)
                .tooltip(tip(format!("{what} {name}")))
                .child(name)
        });
        let band = div()
            .id(SharedString::from(format!("review-head-{group}")))
            .mx(look.length(token::SPACE_3))
            .when(!first, |band| band.mt(look.length(token::SPACE_6)))
            .mb(look.length(token::SPACE_3))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(ground)
            .child(glyph(mark, look.length(token::SPACE_4), ink))
            .child(div().flex_1().min_w_0().text_size(look.length(token::TEXT_BASE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(title.clone()))
            .children(aside);
        labelled(band, Role::Heading, title).into_any_element()
    }

    /// An item whole: its kind, words, Job and age, why, the Operator's read, its form, and what answers it.
    fn item_card(&self, group: usize, at: usize, nested: bool, window: &Window, look: &Look, cx: &Context<Self>) -> AnyElement {
        let item = &self.review.groups[group].items[at];
        let key = key_of(item);
        // The item with the keys is lifted only while the list holds them; Esc out leaves it plain.
        let on = self.selected.as_deref() == Some(key.as_str()) && self.focus.contains_focused(window, cx);
        let kind = kind_of(item);
        let card = matches!(item.answer, ToReviewAnswer::OperatorAnswer { .. });
        let mark = div()
            .id(SharedString::from(format!("review-kind:{key}")))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_BADGE))
            .px(look.length(token::SPACE_2))
            .rounded_full()
            .bg(look.color(kind.ground))
            .text_color(look.color(kind.hue))
            .text_size(look.length(token::TEXT_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .tooltip(tip(item.row.glyph.said.clone()))
            .child(glyph(kind.glyph, look.length(token::SPACE_3), look.color(kind.hue)))
            .child(kind.word);
        let (from, from_ink, from_ground, from_mark) = match (&item.operator, card) {
            (Some(operator), true) => (operator.name.clone(), token::OPERATOR, token::OPERATOR_FAINT, "bot"),
            _ => (item.job.title.clone(), token::FG_DEFAULT, token::BG_HOVER, "box"),
        };
        let said = format!("From {from}");
        let from = labelled(
            div()
                .id(SharedString::from(format!("review-from:{key}")))
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_BADGE))
                .px(look.length(token::SPACE_2))
                .max_w(look.length(token::SPACE_12) * 4.)
                .rounded_full()
                .bg(look.color(from_ground))
                .text_color(look.color(from_ink))
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .tooltip(tip(said.clone()))
                .child(glyph(from_mark, look.length(token::SPACE_3), look.color(token::FG_MUTED)))
                .child(div().min_w_0().truncate().child(from)),
            Role::Image,
            said,
        );
        let since = DateTime::parse_from_rfc3339(item.row.since.as_str()).ok().map(|then| then.with_timezone(&Local).format("%H:%M").to_string());
        let age = div()
            .id(SharedString::from(format!("review-age:{key}")))
            .flex_none()
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_SUBTLE))
            .when_some(since, |age, since| age.tooltip(tip(format!("Waiting since {since}"))))
            .child(ago(item.row.since.as_str(), Utc::now()));
        let head = div()
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_3))
            .child(div().flex_none().h(look.length(token::LEADING_SM)).flex().items_center().child(mark))
            .child(div().flex_1().min_w_0().text_size(look.length(token::TEXT_BASE)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child(item.row.text.clone()))
            .child(div().flex_none().h(look.length(token::LEADING_SM)).flex().items_center().gap(look.length(token::SPACE_2)).child(from).child(age));
        let why = (!item.why.is_empty()).then(|| div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(item.why.clone()));
        // A Job's item has the Operator's read of it; an Operator's card has its own read, drawn under its form.
        let read = item.operator_read.as_ref().map(|read| read.read.clone()).or_else(|| item.read.clone().filter(|_| item.form.is_none()));
        let read = read.map(|read| read_block(&key, read, look));
        let focus = self.takes.get(&key).cloned().unwrap_or_default();
        let form = item.form.as_ref().map(|form| item_form(&key, form, item.read.as_deref().filter(|_| card), &focus, look, self.form_press(&key, cx)));
        let tries = match &item.answer {
            ToReviewAnswer::AnswerReadyToTry { cards } => cards.iter().map(|one| try_well(&key, one, look)).collect(),
            _ => Vec::new(),
        };
        let presses = if takes_of(item).is_none() { self.presses(&key, item, on, window, look, cx) } else { None };
        let accent = look.color(token::ACCENT);
        let edge = if on { accent } else { look.color(token::BORDER_SUBTLE) };
        let strong = look.color(token::BORDER_STRONG);
        let pick_key = key.clone();
        let body = div()
            .id(SharedString::from(format!("review-item:{key}")))
            .ml(look.length(if nested { token::SPACE_8 } else { token::SPACE_3 }))
            .mr(look.length(token::SPACE_3))
            .mb(look.length(token::SPACE_3))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .p(look.length(token::SPACE_4))
            .rounded(look.length(token::RADIUS_LG) * 1.5)
            .border(look.length(token::BORDER_WIDTH))
            .border_color(edge)
            .bg(look.color(token::BG_RAISED))
            .when(on, |body| body.shadow(look.shadows(token::SHADOW_CARD)))
            .when(!on, |body| body.hover(move |style| style.border_color(strong)))
            .on_click(cx.listener(move |this, _, window, cx| this.select(&pick_key, window, cx)))
            .child(head)
            .children(why)
            .children(read)
            .children(form)
            .children(tries)
            .children(presses);
        labelled(body, Role::Article, item.row.text.clone()).into_any_element()
    }

    /// What answers the item: a press each, the pick filled, its key shown on the item with the keys.
    fn presses(&self, key: &str, item: &ToReviewItem, on: bool, _window: &Window, look: &Look, cx: &Context<Self>) -> Option<Div> {
        let offers = offers(item);
        if offers.is_empty() {
            return None;
        }
        let rows = offers.into_iter().enumerate().map(|(at, offer)| {
            let weight = match offer.pick {
                Some("My pick") => Weight::Pick,
                Some(_) => Weight::JobPick,
                None => Weight::Plain,
            };
            let said = match (offer.pick, &offer.cost) {
                (Some(pick), Some(cost)) => format!("{pick}. {cost}"),
                (Some(pick), None) => pick.to_string(),
                (None, Some(cost)) => cost.clone(),
                (None, None) => offer.label.clone(),
            };
            let name = match offer.pick {
                Some(pick) => format!("{}, {pick}", offer.label),
                None => offer.label.clone(),
            };
            let element = press(SharedString::from(format!("review-press:{key}:{at}")), offer.label.clone().into(), None, (on && at < 9).then(|| SharedString::from((at + 1).to_string())), weight, look).tooltip(tip(said));
            let (key, reply) = (key.to_string(), offer.reply);
            labelled(pressed(element, cx, move |this, window, cx| this.answer(&key, reply.clone(), window, cx)), Role::Button, name)
        });
        Some(div().flex().flex_wrap().gap(look.length(token::SPACE_2)).children(rows))
    }
}

/// A feature's heading under a sub project: lighter than the group's band, set in with the items under it.
fn feature_head(feature: &SessionFeature, look: &Look) -> AnyElement {
    let line = div()
        .id(SharedString::from(format!("review-feature-{}", feature.slug)))
        .ml(look.length(token::SPACE_6))
        .mr(look.length(token::SPACE_3))
        .mb(look.length(token::SPACE_2))
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL))
        .px(look.length(token::SPACE_2))
        .border_b(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .tooltip(tip(format!("Feature {} in {}", feature.title, feature.area_title)))
        .child(glyph("layers", look.length(token::SPACE_3) + look.length(token::SPACE_1) / 4., look.color(token::ASK_FEATURES)))
        .child(div().flex_none().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(feature.title.clone()))
        .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(feature.area_title.clone()));
    labelled(line, Role::Heading, feature.title.clone()).into_any_element()
}

/// The Operator's read of an item, on its muted ground.
fn read_block(key: &str, read: String, look: &Look) -> AnyElement {
    labelled(
        div()
            .id(SharedString::from(format!("review-read:{key}")))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG) * 1.25)
            .bg(look.color(token::OPERATOR_MUTED))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .mb(look.length(token::SPACE_1))
                    .text_size(look.length(token::TEXT_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::OPERATOR))
                    .child(glyph("bot", look.length(token::SPACE_3) + look.length(token::SPACE_1) / 4., look.color(token::OPERATOR)))
                    .child("My read"),
            )
            .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).child(read.clone())),
        Role::Paragraph,
        read,
    )
    .into_any_element()
}

/// A branch offered to try, in a well: its name and tip, and what the Job says it holds.
fn try_well(key: &str, card: &ipc::ToReviewCard, look: &Look) -> AnyElement {
    let short: String = card.tip.chars().take(7).collect();
    let mono = look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default();
    labelled(
        div()
            .id(SharedString::from(format!("review-try:{key}:{}", card.branch)))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::SURFACE_WELL))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(glyph("git-branch", look.length(token::SPACE_3) + look.length(token::SPACE_1) / 4., look.color(token::FG_MUTED)))
                    .child(div().font_family(mono.clone()).text_color(look.color(token::FG_DEFAULT)).child(card.branch.clone()))
                    .child(div().font_family(mono).child(short)),
            )
            .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).child(card.about.clone())),
        Role::Group,
        card.branch.clone(),
    )
    .into_any_element()
}

impl Render for ToReviewList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let look = &look;
        let title = div()
            .id("to-review-title")
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(glyph("bell-ring", look.length(token::SPACE_4), look.color(token::YOU)))
            .child(div().text_size(look.length(token::TEXT_LG)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child("To review"));
        let title = labelled(title, Role::Heading, "To review");
        let body = if self.entries.is_empty() {
            labelled(div().id("to-review-empty").p(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED)).child("Nothing waits on you"), Role::Status, "Nothing waits on you").into_any_element()
        } else {
            div().flex_1().min_h_0().pt(look.length(token::SPACE_3)).child(list(self.state.clone(), cx.processor(|this, ix: usize, window, cx| this.line(ix, window, cx))).size_full()).into_any_element()
        };
        let root = div()
            .id("to-review")
            .key_context("call")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_act))
            .on_key_down(cx.listener(|_, event: &gpui::KeyDownEvent, window, cx| {
                if crate::keymap::traverse(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(look.length(token::RADIUS_LG) * 1.5)
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_SUNKEN))
            .font_family(sans(look))
            .text_size(look.length(token::TEXT_SM))
            .text_color(look.color(token::FG_DEFAULT))
            .child(title)
            .child(body);
        labelled(root, Role::Region, "To review")
    }
}
