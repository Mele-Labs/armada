//! The question deck (`job-view.md`, B4.4): one question at a time, its options numbered, Other
//! last, and Answer, Next and Skip under them.

use gpui::{anchored, canvas, deferred, div, point, prelude::*, px, Anchor, AnyElement, Bounds, Context, FontWeight, Pixels, Role, SharedString, Window};
use gpui_component::input::TextareaState;
use ipc::{
    AnswerSessionAsk, AnswerWaiting, AskedQuestion, CallAnswer, DismissWaiting, QuestionAnswer, SendSessionMessage, SendSessionMessageBody,
    SessionId,
};

use super::acts::{kbd, refusal, Mode, SHEET};
use std::rc::Rc;

use super::deck_quiz::{Buttons, QuizCard, Skip};
use super::dock::{Pinned, Thing};
use super::keys::{Card, Run};
use super::rows::{glyph, mono, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};


fn encoded<T: serde::Serialize>(body: &T) -> Result<String, String> {
    ipc::encode(body).map_err(|why| format!("{why:?}"))
}

/// Where a question deck stands: the front question, what is picked for each, and whether Other is on.
#[derive(Default, Clone)]
pub(super) struct Deck {
    pub front: usize,
    pub picked: Vec<Vec<usize>>,
    pub other: Vec<bool>,
    pub sending: bool,
    /// The option under the pointer, and the one with the keys, as (question, option): its preview is shown.
    pub hover: Option<(usize, usize)>,
    pub focused: Option<(usize, usize)>,
    /// A question he skipped, and one he asked for more like, by question.
    pub skipped: Vec<bool>,
    pub more: Vec<bool>,
    /// The question whose talk is open in place, and whether the round-end step is the one in front.
    pub talking: Option<usize>,
    pub ending: bool,
    /// The round-end option chosen, by its place in the order drawn: the agent's pick first, then the other, then Other.
    pub end_pick: Option<usize>,
}

impl Deck {
    /// He has started on it: a pick, a step past the first question, a skip, a talk or the round's end. A pointer or the keys
    /// merely over an option are not a start.
    pub fn started(&self) -> bool {
        self.front > 0 || self.picked.iter().any(|one| !one.is_empty()) || self.other.contains(&true) || self.skipped.contains(&true) || self.more.contains(&true) || self.talking.is_some() || self.ending || self.end_pick.is_some()
    }
}

thread_local! {
    /// The window's size at the last draw of a deck, so a preview can choose its side.
    static ROOM: std::cell::Cell<gpui::Size<Pixels>> = std::cell::Cell::new(gpui::Size::default());
}

/// Electron's gap between the panel and a preview, and the narrowest a preview beside it may be.
const GAP: f32 = 8.;
const MIN_BESIDE: f32 = 160.;

/// What a deck answers.
#[derive(Clone)]
pub(super) enum Source {
    Call(String),
    Lapsed(String),
    Waiting(String),
    /// A quiz round: the card holds what the wire says of it.
    Quiz(Rc<QuizCard>),
}

fn name_of(question: &AskedQuestion) -> &str {
    if question.header.trim().is_empty() { &question.question } else { &question.header }
}

fn question_title(question: &AskedQuestion) -> String {
    let header = question.header.trim();
    if header.is_empty() { question.question.clone() } else { format!("{header}: {}", question.question) }
}

impl JobView {
    pub(super) fn deck_of(&self, id: &str, key: &str, count: usize) -> Deck {
        let mut deck = self.dock_of(id).and_then(|dock| dock.decks.get(key).cloned()).unwrap_or_default();
        deck.picked.resize(count, Vec::new());
        deck.other.resize(count, false);
        deck.skipped.resize(count, false);
        deck.more.resize(count, false);
        deck
    }

    /// What is chosen for question `at`: the options picked, and the words typed when Other is on.
    pub(super) fn chosen_for(&self, key: &str, at: usize, question: &AskedQuestion, deck: &Deck, cx: &Context<Self>) -> Vec<String> {
        let mut chosen: Vec<String> = deck.picked[at].iter().filter_map(|n| question.options.get(*n)).map(|option| option.label.clone()).collect();
        if deck.other[at] {
            let words = self.typed_in(&format!("dock:{key}:{at}"), Mode::Note, cx);
            if !words.trim().is_empty() {
                chosen.push(words.trim().to_string());
            }
        }
        chosen
    }

    /// An option or the Other row: a box that is on or off, in the deck's hue.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn choice_row(&self, id: String, number: usize, label: &str, description: &str, on: bool, multi: bool, chip: Option<&str>, look: &Look) -> gpui::Stateful<gpui::Div> {
        let words = div()
            .flex_1()
            .flex()
            .flex_col()
            .min_w_0()
            .child(div().text_size(look.length(token::TEXT_BASE)).line_height(look.length(token::LEADING_BASE)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(label.to_string())))
            .children((!description.is_empty()).then(|| div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(description.to_string()))))
            .into_any_element();
        self.choice_row_in(id, number, words, on, multi, chip, look)
    }

    /// The same row with its own content in place of the label and its words, as Other's typing box.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn choice_row_in(&self, id: String, number: usize, body: AnyElement, on: bool, multi: bool, chip: Option<&str>, look: &Look) -> gpui::Stateful<gpui::Div> {
        let hue = look.color(token::STEP_WAITING);
        div()
            .id(SharedString::from(id))
            .focusable()
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG))
            .cursor_pointer()
            .bg(if on { hue.opacity(0.14) } else { look.color(token::FG_DEFAULT).opacity(0.04) })
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if on { hue } else { look.color(token::FG_DEFAULT).opacity(0.07) })
            .hover(|style| style.border_color(hue.opacity(0.6)))
            .child(div().flex_none().font_family(mono(look)).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_SUBTLE)).child(format!("{number}")))
            // A several-pick question draws a box on every row, filled once the row is picked.
            .children(multi.then(|| super::deck_quiz::checkbox(look, on)))
            .child(body)
            .children(chip.map(|text| kbd(look, text)))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn deck(&self, id: &SharedString, key: &str, questions: &[AskedQuestion], can_skip: bool, no_other: bool, source: Source, look: &Look, cx: &Context<Self>) -> Pinned {
        self.deck_with(id, key, questions, &[], can_skip, no_other, source, look, cx)
    }

    /// A deck whose options may carry stills: those options are cards above the rows.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn deck_with(&self, id: &SharedString, key: &str, questions: &[AskedQuestion], stills: &[ipc::WaitingOption], can_skip: bool, no_other: bool, source: Source, look: &Look, cx: &Context<Self>) -> Pinned {
        let hue = look.color(token::STEP_WAITING);
        let deck = self.deck_of(id, key, questions.len());
        let front = deck.front.min(questions.len().saturating_sub(1));
        let Some(question) = questions.get(front) else { return Pinned::body(div().into_any_element()) };
        let quiz = match &source {
            Source::Quiz(card) => Some(card.clone()),
            _ => None,
        };
        let total = questions.len();
        let last = front + 1 == total;
        let target = self.is_target(&format!("question:{key}"));
        let answers: Vec<(String, Vec<String>)> = questions.iter().enumerate().map(|(at, q)| (q.question.clone(), self.chosen_for(key, at, q, &deck, cx))).collect();
        // A question is settled once it is answered or skipped; the round goes on when every one is.
        let settled: Vec<bool> = (0..total).map(|at| deck.skipped[at] || !answers[at].1.is_empty()).collect();
        let all_settled = settled.iter().all(|one| *one);
        let here_settled = settled[front];
        let asked_multi = question.multi_select;
        // A question holding two picks draws its boxes as a several-pick question does, whatever it was asked as.
        let multi = asked_multi || deck.picked[front].len() >= 2;
        let role = if multi { Role::CheckBox } else { Role::RadioButton };
        let page = self.pages.get(id);
        let looking = deck.hover.or(deck.focused).filter(|(at, _)| *at == front).map(|(_, n)| n);
        // The round's dots: an answered question's is filled, and pressing one goes back to that question.
        let dots = (total > 1 || quiz.is_some()).then(|| {
            let in_front = (!deck.ending).then_some(front);
            div().flex().items_center().gap(look.length(token::SPACE_1)).ml_auto().children(questions.iter().enumerate().map(|(at, q)| {
                let done = !answers[at].1.is_empty();
                let skipped = deck.skipped[at];
                let deck_key = key.to_string();
                let name = if done {
                    format!("{}: {}", name_of(q), answers[at].1.join(", "))
                } else if skipped {
                    format!("{}: skipped", name_of(q))
                } else {
                    name_of(q).to_string()
                };
                labelled(
                    div()
                        .id(SharedString::from(format!("step:{key}:{at}")))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(look.length(token::SPACE_6))
                        .rounded(look.length(token::RADIUS_MD))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(if in_front == Some(at) { hue } else { look.color(token::BORDER_DEFAULT) })
                        .bg(if done { hue } else { gpui::transparent_black() })
                        .text_color(look.color(if done { token::BG_SUNKEN } else { token::FG_MUTED }))
                        .when(skipped, |dot| dot.opacity(0.5))
                        .font_family(mono(look))
                        .text_size(look.length(token::TEXT_2XS))
                        .cursor_pointer()
                        .tooltip(tip(name.clone()))
                        .child(if done { glyph(look, "check", Size::Small, look.color(token::BG_SUNKEN)).into_any_element() } else { div().child(format!("{}", at + 1)).into_any_element() })
                        .on_click(cx.listener(move |this, _, _, cx| this.deck_front(&deck_key, total, at, cx))),
                    Role::Button,
                    name,
                )
            }))
            .into_any_element()
        });
        if let (Some(card), true) = (&quiz, deck.ending) {
            return self.round_end(id, key, card, &source, &deck, total, answers, dots.unwrap_or_else(|| div().into_any_element()), look, cx);
        }
        // The options fold under an open talk: their labels only, dimmed, until he picks.
        let folded = quiz.is_some() && deck.talking == Some(front);
        let options = question.options.iter().enumerate().map(|(n, option)| {
            let deck_key = key.to_string();
            let row_key = format!("answer:{key}:{front}:{n}");
            let mut row = self
                .choice_row(row_key.clone(), n + 1, &option.label, if folded { "" } else { &option.description }, deck.picked[front].contains(&n), multi, None, look)
                .tooltip(tip("Hold \u{2318} to pick more than one, by click or by number"))
                .on_click(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if event.modifiers().platform {
                        this.deck_toggle(&deck_key, front, total, n, window, cx)
                    } else {
                        this.deck_pick(&deck_key, front, total, n, asked_multi, window, cx)
                    }
                }));
            // An option with a preview shows it while the pointer or the keys are on it, as Electron's.
            if let (false, Some(page)) = (option.preview.is_empty(), page) {
                let spot = page.keys.spot(&row_key, cx);
                let hover_key = key.to_string();
                row = row.track_focus(&spot.focus).on_hover(cx.listener(move |this, over: &bool, _, cx| this.deck_look(&hover_key, total, front, n, *over, false, cx)));
                let (focus, drawn, me, focus_key, was) = (spot.focus.clone(), spot.bounds.clone(), cx.entity().downgrade(), key.to_string(), deck.focused == Some((front, n)));
                row = row.child(
                    canvas(
                        move |bounds, window, cx| {
                            drawn.set(bounds);
                            let now = focus.is_focused(window);
                            if now != was {
                                let (me, focus_key) = (me.clone(), focus_key.clone());
                                cx.defer(move |cx| {
                                    let _ = me.update(cx, |this, cx| this.deck_look(&focus_key, total, front, n, now, true, cx));
                                });
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                );
            }
            labelled(row, role, option.label.clone()).into_any_element()
        });
        let frame = page.map(|page| page.keys.spot(&format!("deck-frame:{key}"), cx));
        let preview = looking
            .and_then(|n| question.options.get(n).filter(|option| !option.preview.is_empty()).map(|option| (n, option.preview.clone())))
            .and_then(|(n, text)| Some((page?.keys.spot(&format!("answer:{key}:{front}:{n}"), cx).bounds.get(), frame.as_ref()?.bounds.get(), text)))
            .map(|(row, frame, text)| preview_card(&text, row, frame, look));
        // Options the asker drew as stills show them above the rows; a press on a still opens it large, its words pick it.
        let stills_of = stills;
        let stills = crate::option_pictures::stills(key, stills_of, deck.picked[front].first().copied(), self.port(cx), hue, look, &|n| {
            let deck_key = key.to_string();
            Box::new(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                if event.modifiers().platform {
                    this.deck_toggle(&deck_key, front, total, n, window, cx)
                } else {
                    this.deck_pick(&deck_key, front, total, n, asked_multi, window, cx)
                }
            }))
        }, cx);
        // A pictured option is its card above; only options in words are rows.
        let pictured = |n: usize| stills_of.get(n).is_some_and(|option| option.picture.is_some());
        let other_on = deck.other[front];
        let skip = if quiz.is_some() {
            Skip::Question
        } else if !can_skip {
            Skip::Never
        } else if total == 1 {
            Skip::Whole
        } else {
            Skip::Question
        };
        let sending = deck.sending;
        let ready = if last { all_settled && !sending } else { here_settled };
        let primary = match (&quiz, last) {
            (Some(_), true) => "Send round",
            (None, true) => "Answer",
            (_, false) => "Next",
        };
        if let Some(page) = self.pages.get(id) {
            let (go_id, go_key, go_source, go_answers) = (id.clone(), key.to_string(), source.clone(), answers.clone());
            let (other_key, skip_id, skip_key, skip_source) = (key.to_string(), id.clone(), key.to_string(), source.clone());
            page.keys.set(
                &format!("question:{key}"),
                Some(Card {
                    at: usize::MAX / 2,
                    kind: "Question".into(),
                    title: question_title(question),
                    yes: (last && ready).then(|| -> (String, Run) {
                        (primary.into(), Rc::new(move |this, window, cx| this.deck_primary(&go_id, &go_key, &go_source, go_answers.clone(), total, front, window, cx)))
                    }),
                    change: (!no_other).then(|| -> (String, Run) { ("Other".into(), Rc::new(move |this, window, cx| this.deck_other(&other_key, front, total, multi, window, cx))) }),
                    send_back: None,
                    no: (skip != Skip::Never).then(|| -> (String, Run) {
                        (
                            "Skip question".into(),
                            Rc::new(move |this, window, cx| {
                                if skip == Skip::Whole {
                                    this.deck_skip(&skip_id, &skip_source, window, cx)
                                } else {
                                    this.deck_skip_question(&skip_key, front, total, cx)
                                }
                            }),
                        )
                    }),
                }),
            );
            // The note under each question is made on the next frame, with the words kept for it.
            if !matches!(source, Source::Waiting(_)) {
                page.cards.kept_seen.borrow_mut().push((format!("dnote:{key}:{front}"), SHEET, true, false));
            }
        }
        let footer = self.deck_buttons(id, key, &source, Buttons { front, total, primary, ready, target, skip, more: deck.more[front], talking: quiz.is_some() && deck.talking == Some(front), answers: answers.clone(), question: question.question.clone() }, look, cx);
        // Enter in the typed Other box does what the footer's primary press does.
        let typed_box = other_on
            .then(|| self.box_of(&format!("dock:{key}:{front}"), Mode::Note, "Other", look, cx))
            .flatten()
            .map(|boxed| {
                let (enter_id, enter_key, enter_source, enter_answers) = (id.clone(), key.to_string(), source.clone(), answers.clone());
                div().w_full().child(boxed).capture_action(cx.listener(move |this, _: &gpui_component::input::Enter, window, cx| {
                    cx.stop_propagation();
                    if ready {
                        this.deck_primary(&enter_id, &enter_key, &enter_source, enter_answers.clone(), total, front, window, cx);
                    }
                }))
            });
        let other = (!no_other).then(|| {
            let deck_key = key.to_string();
            // With Other on, its row holds the typing box in place of the word; a press in the box is not a press on the row.
            let row = match typed_box {
                Some(boxed) => self
                    .choice_row_in(format!("answer:{key}:{front}:other"), question.options.len() + 1, div().flex_1().min_w_0().on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(boxed).into_any_element(), other_on, multi, None, look)
                    .on_click(cx.listener(move |this, _, window, cx| this.deck_other(&deck_key, front, total, multi, window, cx))),
                None => self
                    .choice_row(format!("answer:{key}:{front}:other"), question.options.len() + 1, "Other", "", other_on, multi, target.then_some("\u{2325}E"), look)
                    .on_click(cx.listener(move |this, _, window, cx| this.deck_other(&deck_key, front, total, multi, window, cx))),
            };
            labelled(row, role, "Other").into_any_element()
        });
        let note_box = (!matches!(source, Source::Waiting(_))).then(|| self.box_of(&format!("dnote:{key}:{front}"), Mode::Note, "Note", look, cx)).flatten();
        let talking = quiz.is_some() && deck.talking == Some(front);
        let talk = match &quiz {
            Some(card) => self.quiz_talk(id, key, front, card, talking, look, cx),
            // Any other question has a talk only once Explain asked on it.
            None => self.explain_talk(&super::explain::deck_key(key, front), look, cx),
        };
        let said = self.dock_of(id).and_then(|dock| dock.said.get(&format!("question:{key}")).cloned());
        let body = labelled(
            div()
                .id(SharedString::from(format!("deck:{key}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_4))
                .children(stills)
                .children(talk)
                // The options fold under an open talk, dimmed, until he picks.
                .child(labelled(
                    div()
                        .id(SharedString::from(format!("options:{key}")))
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_2))
                        .when(talking, |group| group.opacity(0.5))
                        .children(options.into_iter().enumerate().filter(|(n, _)| !pictured(*n)).map(|(_, row)| row))
                        .children(other),
                    Role::Group,
                    "Options",
                ))
                .children(note_box)
                .children(said.map(|why| refusal(look, key, why)))
                .children(frame.map(|frame| {
                    let drawn = frame.bounds.clone();
                    canvas(
                        move |bounds, window, _| {
                            drawn.set(bounds);
                            ROOM.with(|room| room.set(window.viewport_size()));
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                }))
                .children(preview),
            Role::Group,
            question.question.clone(),
        )
        .into_any_element();
        let stepper = match (&quiz, dots) {
            (Some(card), Some(dots)) => Some(self.quiz_band(card, dots, look)),
            (None, dots) => dots,
            (Some(_), None) => None,
        };
        Pinned {
            stepper,
            head: Some(div().text_size(look.length(token::TEXT_BASE)).line_height(look.length(token::LEADING_BASE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(question.question.clone())).into_any_element()),
            body,
            foot: Some(labelled(super::acts::gated(div().id(SharedString::from(format!("answers:{key}"))).w_full().child(footer), self.off_shown_to("/sessions/waiting/answer", cx)), Role::Toolbar, "Answers").into_any_element()),
        }
    }

    /// The pointer or the keys came onto an option, or left it.
    #[allow(clippy::too_many_arguments)]
    fn deck_look(&mut self, key: &str, total: usize, front: usize, n: usize, on: bool, keys: bool, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let mut deck = self.deck_of(&id, key, total);
        let slot = if keys { &mut deck.focused } else { &mut deck.hover };
        let next = if on { Some((front, n)) } else { slot.filter(|one| *one != (front, n)) };
        if *slot == next {
            return;
        }
        *slot = next;
        if let Some(dock) = self.dock_mut() {
            dock.decks.insert(key.to_string(), deck);
        }
        cx.notify();
    }

    pub(super) fn deck_pick(&mut self, key: &str, front: usize, total: usize, n: usize, multi: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let mut deck = self.deck_of(&id, key, total);
        deck.skipped[front] = false;
        deck.talking = None;
        if multi {
            Self::flip_pick(&mut deck, front, n);
        } else {
            deck.picked[front] = vec![n];
            deck.other[front] = false;
            if front + 1 < total {
                deck.front = front + 1;
            }
        }
        if let Some(dock) = self.dock_mut() {
            dock.decks.insert(key.to_string(), deck);
        }
        self.aim(&format!("question:{key}"));
        window.focus(&self.dock_focus, cx);
        cx.notify();
    }

    /// ⌘ and a press, or ⌘ and a number: the option joins the picks of that question, or leaves them, on any question,
    /// and the question stays in front.
    pub(super) fn deck_toggle(&mut self, key: &str, front: usize, total: usize, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let mut deck = self.deck_of(&id, key, total);
        deck.skipped[front] = false;
        deck.talking = None;
        deck.front = front;
        Self::flip_pick(&mut deck, front, n);
        if let Some(dock) = self.dock_mut() {
            dock.decks.insert(key.to_string(), deck);
        }
        self.aim(&format!("question:{key}"));
        window.focus(&self.dock_focus, cx);
        cx.notify();
    }

    fn flip_pick(deck: &mut Deck, front: usize, n: usize) {
        match deck.picked[front].iter().position(|one| *one == n) {
            Some(at) => {
                deck.picked[front].remove(at);
            }
            None => deck.picked[front].push(n),
        }
    }

    pub(super) fn deck_other(&mut self, key: &str, front: usize, total: usize, multi: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let mut deck = self.deck_of(&id, key, total);
        let on = if multi { !deck.other[front] } else { true };
        deck.other[front] = on;
        deck.skipped[front] = false;
        deck.talking = None;
        if !multi {
            deck.picked[front].clear();
        }
        deck.front = front;
        if let Some(dock) = self.dock_mut() {
            dock.decks.insert(key.to_string(), deck);
        }
        self.aim(&format!("question:{key}"));
        if on {
            let area = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 4));
            area.update(cx, |area, cx| area.focus(window, cx));
            if let Some(page) = self.pages.get_mut(&id) {
                page.cards.boxes.entry(format!("dock:{key}:{front}:{:?}", Mode::Note)).or_insert(area);
            }
        }
        cx.notify();
    }

    pub(super) fn deck_front(&mut self, key: &str, total: usize, to: usize, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let mut deck = self.deck_of(&id, key, total);
        deck.front = to.min(total.saturating_sub(1));
        deck.ending = false;
        deck.talking = None;
        if let Some(dock) = self.dock_mut() {
            dock.decks.insert(key.to_string(), deck);
        }
        cx.notify();
    }

    /// `1` to `9` pick that option of the front question, or Other one past the last.
    pub(super) fn pick_digit(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        // A handoff card answers its option whichever way he answers questions.
        if let Some(row) = self.keyed_handoff(&id, cx) {
            self.answer_handoff(&row, n - 1, super::handoff::Place::Needs, window, cx);
            return;
        }
        // With buttons, a number presses that option of the question the keys are on, and answers it.
        if let Some((item, count)) = self.keyed_row(&id, cx) {
            if (1..=count).contains(&n) {
                self.answer_row(&item, n - 1, window, cx);
            }
            return;
        }
        let found = {
            let (things, _) = self.things(&id, cx);
            let detail = self.dock_of(&id).and_then(|dock| dock.detail.clone());
            things.iter().find_map(|thing| match thing {
                Thing::Ask(ask) if !ask.call.questions.is_empty() => Some((ask.call.call.clone(), ask.call.questions.clone(), false)),
                Thing::Lapsed(lapsed) => Some((lapsed.id.clone(), lapsed.questions.clone(), false)),
                Thing::Row(row) if !super::dock::row_options(row).is_empty() && detail.as_deref() == Some(&format!("item:{}", row.id)) => Some((
                    row.id.clone(),
                    vec![AskedQuestion {
                        question: row.text.clone(),
                        header: String::new(),
                        multi_select: false,
                        options: super::dock::row_options(row).iter().map(|o| ipc::AskedChoice { label: o.label.clone(), description: String::new(), preview: String::new() }).collect(),
                    }],
                    true,
                )),
                _ => None,
            })
        };
        let Some((key, questions, no_other)) = found else { return };
        self.deck_digit(&key, &questions, no_other, n, false, window, cx);
    }

    /// `n` on the deck under `key`: that option of the front question, Other one past the last, or a choice of a round's end.
    pub(super) fn deck_digit(&mut self, key: &str, questions: &[AskedQuestion], no_other: bool, n: usize, add: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let key = key.to_string();
        let deck = self.deck_of(&id, &key, questions.len());
        let front = deck.front.min(questions.len().saturating_sub(1));
        let Some(question) = questions.get(front) else { return };
        // The round-end step of a quiz has the three options, keep going, wrap up and Other, in that order.
        if deck.ending {
            if n <= 3 && !add {
                self.deck_end_pick(&key, n - 1, window, cx);
            }
            return;
        }
        if add {
            // ⌘ and a number adds an option to the picks; Other has no number to add.
            if n <= question.options.len() {
                self.deck_toggle(&key, front, questions.len(), n - 1, window, cx);
            }
        } else if n <= question.options.len() {
            self.deck_pick(&key, front, questions.len(), n - 1, question.multi_select, window, cx);
        } else if n == question.options.len() + 1 && !no_other {
            self.deck_other(&key, front, questions.len(), question.multi_select, window, cx);
        }
    }

    fn waiting_choice(&self, id: &str, item: &str, label: &str, cx: &Context<Self>) -> Option<u32> {
        let item = self.record(id, cx)?.waiting_for.iter().find(|one| one.id == item)?;
        item.options.iter().position(|option| option.label == label).map(|at| at as u32)
    }

    /// The notes he wrote under the questions, as one line each, for an ask that has one place for a note.
    fn deck_notes(&self, key: &str, questions: &[String], cx: &Context<Self>) -> Vec<(String, String)> {
        questions
            .iter()
            .enumerate()
            .filter_map(|(at, question)| {
                let words = self.typed_in(&format!("dnote:{key}:{at}"), Mode::Note, cx);
                (!words.trim().is_empty()).then(|| (question.clone(), words.trim().to_string()))
            })
            .collect()
    }

    pub(super) fn deck_answer(&mut self, id: &SharedString, key: &str, source: &Source, answers: Vec<(String, Vec<String>)>, window: &mut Window, cx: &mut Context<Self>) {
        // The ask is answered in the Job that asked it, which is a Job below this one when it is in this one's queue.
        let session_id = SessionId::carried(self.ask_owner(id, key, cx));
        // A question he skipped is still answered: Fleet refuses an answer that leaves one out.
        let skipped = self.dock_of(id).and_then(|dock| dock.decks.get(key)).map(|deck| deck.skipped.clone()).unwrap_or_default();
        let asked: Vec<String> = answers.iter().map(|(question, _)| question.clone()).collect();
        let notes = self.deck_notes(key, &asked, cx);
        let answers: Vec<(String, Vec<String>)> = answers
            .into_iter()
            .enumerate()
            .map(|(at, (question, chosen))| if skipped.get(at).copied().unwrap_or(false) { (question, vec!["Skipped".to_string()]) } else { (question, chosen) })
            .collect();
        let note_line = |(question, words): &(String, String)| if asked.len() == 1 { words.clone() } else { format!("{question}: {words}") };
        if let Some(dock) = self.dock_mut() {
            dock.decks.entry(key.to_string()).or_default().sending = true;
        }
        let (route, body): (&'static str, Result<String, String>) = match source {
            Source::Call(call) => (
                "/sessions/ask/answer",
                encoded(&AnswerSessionAsk {
                    session_id,
                    call: call.clone(),
                    answer: CallAnswer::AllowOnce,
                    note: (!notes.is_empty()).then(|| notes.iter().map(note_line).collect::<Vec<_>>().join("\n")),
                    answers: answers.iter().map(|(question, chosen)| QuestionAnswer { question: question.clone(), chosen: chosen.clone() }).collect(),
                    folder: None,
                    kind: None,
                }),
            ),
            Source::Lapsed(_) => {
                let mut lines: Vec<String> = answers.iter().map(|(question, chosen)| format!("Answering your earlier question \"{question}\": {}", chosen.join(", "))).collect();
                lines.extend(notes.iter().map(|(question, words)| format!("Note on \"{question}\": {words}")));
                let text = lines.join("\n");
                ("/sessions/message", encoded(&SendSessionMessageBody { message: SendSessionMessage { session_id, text, attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() }, aim: None, on_screen: None }))
            }
            Source::Waiting(item) => {
                let choice = answers.first().and_then(|(_, chosen)| chosen.first()).and_then(|label| self.waiting_choice(id, item, label, cx));
                ("/sessions/waiting/answer", encoded(&AnswerWaiting { session_id, item_id: item.clone(), choice, text: None, mode: None, fixed: None, extras: Default::default() }))
            }
            Source::Quiz(card) => {
                let deck = self.deck_of(id, key, card.ids.len());
                let words = |box_key: String, cx: &Context<Self>| Some(self.typed_in(&box_key, Mode::Note, cx).trim().to_string()).filter(|words| !words.is_empty());
                let sent: Vec<ipc::QuizAnswer> = card
                    .ids
                    .iter()
                    .enumerate()
                    .map(|(at, question)| {
                        let skipped = deck.skipped[at];
                        ipc::QuizAnswer {
                            question: question.clone(),
                            chosen: if skipped { Vec::new() } else { deck.picked[at].iter().filter_map(|n| card.labels[at].get(*n).cloned()).collect() },
                            other: (!skipped && deck.other[at]).then(|| words(format!("dock:{key}:{at}"), cx)).flatten(),
                            note: words(format!("dnote:{key}:{at}"), cx),
                            skipped,
                            more_like_this: deck.more[at],
                        }
                    })
                    .collect();
                let end = match deck.end_pick {
                    Some(2) => words(format!("dock:{key}:end"), cx).map(|text| ipc::QuizEnd::Other { text }),
                    Some(n) => Some(if card.end_order()[n] == "Wrap up" { ipc::QuizEnd::WrapUp } else { ipc::QuizEnd::KeepGoing }),
                    None => None,
                };
                let Some(end) = end else {
                    if let Some(dock) = self.dock_mut() {
                        dock.decks.entry(key.to_string()).or_default().sending = false;
                    }
                    return;
                };
                // The round is answered in the Job that asked it, which is a Job below this one when it is in this one's queue.
                let session_id = SessionId::carried(self.ask_owner(id, key, cx));
                ("/sessions/quiz/answer", encoded(&ipc::AnswerQuizRound { session_id, round: card.round.clone(), answers: sent, end }))
            }
        };
        for at in 0..asked.len() {
            self.forget_box_words(&format!("dnote:{key}:{at}"), cx);
        }
        if let Source::Lapsed(lapse) = source {
            if let Some(dock) = self.dock_mut() {
                dock.hidden.insert(lapse.clone());
                dock.detail = None;
            }
        }
        let said_key = format!("question:{key}");
        let release = key.to_string();
        // Fleet's `SESSION_WAITING_UNHELD` on a call or a waiting row: it is no longer waiting anywhere, so the row goes.
        let gone = self.rows_of_ask(id, key, source, cx);
        let job = id.clone();
        self.post_with(
            id.clone(),
            route,
            body,
            move |this, why, cx| {
                let unheld = this.refused_unheld() && !gone.is_empty();
                if unheld {
                    this.put_away(&job, gone);
                }
                if let Some(dock) = this.dock_mut() {
                    if let Some(deck) = dock.decks.get_mut(&release) {
                        deck.sending = false;
                    }
                    if !unheld {
                        dock.said.insert(said_key, why);
                    }
                }
                cx.notify();
            },
            window,
            cx,
        );
        cx.notify();
    }

    /// Whether Fleet refused the act just posted because nothing waits under its item any more.
    pub(super) fn refused_unheld(&self) -> bool {
        self.refused.as_ref().and_then(|refusal| refusal.code.as_deref()) == Some("fleet.session_waiting_unheld")
    }

    /// Rows of Job `job`'s Needs you off his screen, with their card.
    pub(super) fn put_away(&mut self, job: &SharedString, rows: Vec<String>) {
        if let Some(page) = self.pages.get_mut(job) {
            for row in &rows {
                page.dock.said.remove(&format!("item:{row}"));
            }
            page.dock.hidden.extend(rows);
        }
    }

    /// The refusal being handled says nothing is waiting under the item: its rows are gone from his screen.
    pub(super) fn put_away_if_unheld(&mut self, job: &SharedString, rows: Vec<String>) {
        if self.refused_unheld() {
            self.put_away(job, rows);
        }
    }

    /// What leaves his screen with the ask `key` of Job `id`'s card: a waiting row is its own id; a call is its key and every
    /// `ask:` and `perm:` row of it. Nothing for a round or a lapsed question, which settle on their own.
    fn rows_of_ask(&self, id: &str, key: &str, source: &Source, cx: &gpui::App) -> Vec<String> {
        match source {
            Source::Waiting(item) => vec![item.clone()],
            Source::Call(call) => {
                let rows = self.needs_of(id, cx).into_iter().flat_map(|view| view.sections.iter().flat_map(|section| &section.rows)).filter(|row| super::one_ask::call_of(&row.id) == Some(call.as_str())).map(|row| row.id.clone());
                [key.to_string(), super::one_ask::call_key(call)].into_iter().chain(rows).collect()
            }
            Source::Quiz(_) | Source::Lapsed(_) => Vec::new(),
        }
    }

    pub(super) fn deck_skip(&mut self, id: &SharedString, source: &Source, window: &mut Window, cx: &mut Context<Self>) {
        match source {
            Source::Call(call) => {
                let owner = self.ask_owner(id, call, cx);
                let body = encoded(&AnswerSessionAsk { session_id: SessionId::carried(owner), call: call.clone(), answer: CallAnswer::Refuse, note: None, answers: Vec::new(), folder: None, kind: None });
                let (gone, job) = (self.rows_of_ask(id, call, source, cx), id.clone());
                self.post_with(id.clone(), "/sessions/ask/answer", body, move |this, _, _| this.put_away_if_unheld(&job, gone), window, cx);
            }
            Source::Lapsed(lapse) => {
                if let Some(dock) = self.dock_mut() {
                    dock.hidden.insert(lapse.clone());
                    dock.detail = None;
                }
            }
            // Dismiss ends the quiz with nothing answered; Fleet tells the Job not to ask it again.
            Source::Quiz(card) => {
                let item = format!("quiz:{}", card.round);
                let owner = self.ask_owner(id, &item, cx);
                let body = encoded(&DismissWaiting { session_id: SessionId::carried(owner), item_id: item.clone(), reason: None, misread: false });
                let (job, row) = (id.clone(), item);
                // A round already settled below is no longer waiting: Fleet refuses with that code and the row has nothing left to dismiss.
                self.post_with(
                    id.clone(),
                    "/sessions/waiting/dismiss",
                    body,
                    move |this, _, cx| {
                        // Fleet's `SESSION_WAITING_UNHELD`: the round was settled already.
                        this.put_away_if_unheld(&job, vec![row]);
                        cx.notify();
                    },
                    window,
                    cx,
                );
            }
            Source::Waiting(item) => {
                let owner = self.ask_owner(id, item, cx);
                let body = encoded(&DismissWaiting { session_id: SessionId::carried(owner), item_id: item.clone(), reason: None, misread: false });
                let (gone, job) = (vec![item.clone()], id.clone());
                self.post_with(id.clone(), "/sessions/waiting/dismiss", body, move |this, _, _| this.put_away_if_unheld(&job, gone), window, cx);
            }
        }
        cx.notify();
    }
}

/// A preview as a card out of the panel, level with its row: right of the panel where it fits whole, then left, then narrowed into the
/// wider side, and with too little room on both, over the row's trailing end. Electron's `PreviewCard`.
fn preview_card(text: &str, row: Bounds<Pixels>, frame: Bounds<Pixels>, look: &Look) -> AnyElement {
    let room = ROOM.with(|room| room.get());
    let (gap, pad) = (px(GAP), look.length(token::SPACE_3));
    // Monospace: as wide as its longest line.
    let longest = text.lines().map(|line| line.chars().count()).max().unwrap_or(0) as f32;
    let width = look.length(token::TEXT_XS) * 0.6 * longest + pad * 2. + look.length(token::BORDER_WIDTH) * 2.;
    let right = room.width - frame.right() - gap * 2.;
    let left = frame.left() - gap * 2.;
    let down = row.top() <= room.height / 2.;
    let y = if down { row.top() } else { row.bottom() };
    let (x, to_left, narrow) = if right >= width {
        (frame.right() + gap, false, None)
    } else if left >= width {
        (frame.left() - gap, true, None)
    } else if right.max(left) >= px(MIN_BESIDE) {
        if right >= left { (frame.right() + gap, false, Some(right)) } else { (frame.left() - gap, true, Some(left)) }
    } else {
        (row.right() - gap, true, None)
    };
    let anchor = match (down, to_left) {
        (true, false) => Anchor::TopLeft,
        (true, true) => Anchor::TopRight,
        (false, false) => Anchor::BottomLeft,
        (false, true) => Anchor::BottomRight,
    };
    let card = div()
        .id("deck-preview")
        .max_h(look.length(token::SPACE_6) * 10.)
        .overflow_hidden()
        .p(pad)
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(look.color(token::BG_SUNKEN))
        .shadow(look.shadows(token::SHADOW_OVERLAY))
        .font_family(mono(look))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(look.color(token::FG_DEFAULT))
        .map(|card| match narrow {
            Some(most) => card.max_w(most),
            None => card.whitespace_nowrap(),
        })
        .children(text.lines().map(|line| div().min_h(look.length(token::LEADING_XS)).child(SharedString::from(line.to_string()))));
    deferred(anchored().position(point(x, y)).anchor(anchor).snap_to_window_with_margin(look.length(token::SPACE_4)).child(labelled(card, Role::Region, "Preview")))
        .with_priority(1)
        .into_any_element()
}
