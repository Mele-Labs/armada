//! What a quiz round adds to the question deck: Discuss in place, More like this, a note under each question,
//! the round-end step, and the band's name and dots. The deck's own rows and keys stay in `deck.rs`.

use std::rc::Rc;

use gpui::{div, prelude::*, AnimationExt as _, AnyElement, Context, FontWeight, Role, SharedString, Window};

use super::acts::{button, Mode, Tone, SHEET};
use crate::card::press::pressed;
use super::deck::{Deck, Source};
use super::dock::Pinned;
use super::keys::{Card, Run};
use super::one_ask::Queued;
use super::review::{Item, Kind};
use super::rows::{glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};

/// Who said a line of a question's talk.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Said {
    You,
    Agent,
}

/// What the card draws and posts of one quiz round, as Fleet's view of it says.
pub(super) struct QuizCard {
    pub round: String,
    pub title: String,
    pub number: u32,
    /// Each question's id, and its option labels, in the order drawn.
    pub ids: Vec<String>,
    pub labels: Vec<Vec<String>>,
    /// Each question's talk so far, oldest first.
    pub talks: Vec<Vec<(Said, String)>>,
    pub left: Vec<String>,
    pub wrap_pick: bool,
}

impl QuizCard {
    /// The band's words.
    pub fn band(&self) -> String {
        format!("Quiz: {}, round {}", self.title, self.number)
    }

    /// The round as the deck draws it, and its questions as the deck asks them: a cost is the option's description.
    pub fn of(view: &ipc::QuizView) -> (Self, Vec<ipc::AskedQuestion>) {
        let card = Self {
            round: view.round.clone(),
            title: view.quiz.clone(),
            number: view.number,
            ids: view.questions.iter().map(|one| one.id.clone()).collect(),
            labels: view.questions.iter().map(|one| one.options.iter().map(|option| option.label.clone()).collect()).collect(),
            talks: view
                .questions
                .iter()
                .map(|one| one.talk.iter().map(|said| (if said.by == ipc::QuizSpeaker::You { Said::You } else { Said::Agent }, said.text.clone())).collect())
                .collect(),
            left: view.left.clone(),
            wrap_pick: view.wrap_pick,
        };
        let questions = view
            .questions
            .iter()
            .map(|one| ipc::AskedQuestion {
                question: one.question.clone(),
                header: one.header.clone(),
                multi_select: one.multi,
                options: one.options.iter().map(|option| ipc::AskedChoice { label: option.label.clone(), description: option.cost.clone(), preview: String::new() }).collect(),
            })
            .collect();
        (card, questions)
    }

    /// The round-end options in the order drawn: the agent's pick first.
    pub fn end_order(&self) -> [&'static str; 2] {
        if self.wrap_pick { ["Wrap up", "Keep going"] } else { ["Keep going", "Wrap up"] }
    }
}

/// The box a several-pick row draws: filled in the card's hue once picked, as the picked row and the dots are.
pub(super) fn checkbox(look: &Look, on: bool) -> gpui::Div {
    let hue = look.color(token::STEP_WAITING);
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::SPACE_4))
        .mt(look.length(token::SPACE_1) * 0.75)
        .rounded(look.length(token::RADIUS_SM))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(if on { hue } else { look.color(token::BORDER_STRONG) })
        .bg(if on { hue } else { gpui::transparent_black() })
        .children(on.then(|| glyph(look, "check", Size::Small, look.color(token::BG_SUNKEN))))
}

/// A button that stays lit while what it opened is on: an accent-muted fill, an accent outline and a check.
fn lit_button(look: &Look, id: SharedString, said: &str, lit: bool, tip_said: &'static str) -> gpui::Stateful<gpui::Div> {
    let accent = look.color(token::ACCENT);
    button(look, id, said, Tone::Secondary, false, None, true)
        .when(lit, |button| button.flex_row_reverse().bg(look.color(token::ACCENT_MUTED)).border_color(accent).child(glyph(look, "check", Size::Small, accent)))
        .tooltip(tip(tip_said))
}

/// A talk under an ask, oldest line first: Discuss on a quiz question and Explain on any ask draw this one. `with` names the
/// started Job the talk is with, at its head; `waiting` is the turning mark while an answer is on its way; `reply` is the box.
pub(super) fn talk(look: &Look, id: SharedString, with: Option<&str>, lines: &[(Said, String)], waiting: bool, reply: Option<AnyElement>) -> AnyElement {
    let muted = look.color(token::FG_MUTED);
    let head = with.map(|title| {
        labelled(
            div()
                .id(SharedString::from(format!("{id}:with")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_3))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(muted)
                .tooltip(tip("A Job this Job started"))
                .child(glyph(look, "corner-down-right", Size::Small, muted))
                .child(div().min_w_0().truncate().child(SharedString::from(title.to_string()))),
            Role::Label,
            title.to_string(),
        )
    });
    let said = lines.iter().enumerate().map(|(n, (by, text))| {
        let you = *by == Said::You;
        labelled(
            div()
                .id(SharedString::from(format!("{id}:line:{n}")))
                .flex()
                .flex_col()
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_MD))
                .bg(if you { look.color(token::FG_DEFAULT).opacity(0.06) } else { gpui::transparent_black() })
                .child(div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).child(if you { "You" } else { "Agent" }))
                .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(text.clone()))),
            Role::ListItem,
            text.clone(),
        )
    });
    // While the answer is on its way: the working mark turning, and the word, quiet under his ask.
    let explaining = waiting.then(|| {
        labelled(
            div()
                .id(SharedString::from(format!("{id}:explaining")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_SUBTLE))
                .child(glyph(look, "loader-circle", Size::Small, look.color(token::TOOL_LOOK)).with_animation(
                    SharedString::from(format!("{id}:turn")),
                    gpui::Animation::new(look.duration(token::DURATION_PULSE)).repeat(),
                    |mark, delta| mark.with_transformation(gpui::Transformation::rotate(gpui::percentage(delta))),
                ))
                .child("Explaining"),
            Role::Status,
            "Explaining",
        )
    });
    let name = with.map_or_else(|| "Talk".to_string(), |title| format!("Talk with {title}"));
    labelled(div().id(id.clone()).flex().flex_col().gap(look.length(token::SPACE_1)).children(head).children(said).children(explaining).children(reply), Role::Group, name).into_any_element()
}

/// What the button row needs of the question in front.
pub(super) struct Buttons {
    pub front: usize,
    pub total: usize,
    /// The primary button's words, and whether it can be pressed.
    pub primary: &'static str,
    pub ready: bool,
    pub target: bool,
    pub skip: Skip,
    pub more: bool,
    /// Whether the talk is open on this question.
    pub talking: bool,
    pub answers: Vec<(String, Vec<String>)>,
    /// The question in front, in its words, which Explain asks about.
    pub question: String,
}

/// What Skip question does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Skip {
    /// Not offered.
    Never,
    /// Leaves this question and moves on.
    Question,
    /// The ask has one question: it refuses the ask, as Skip always did.
    Whole,
}

impl JobView {
    /// The round Fleet carries on the item `item` of Job `id`, ready to draw.
    pub(super) fn quiz_card(&self, id: &str, item: &str, cx: &gpui::App) -> Option<(QuizCard, Vec<ipc::AskedQuestion>)> {
        let owner = self.ask_owner(id, item, cx);
        let view = self.record(&owner, cx)?.waiting_for.iter().find(|one| one.id == item)?.quiz.as_ref()?;
        Some(QuizCard::of(view))
    }

    /// The Job an ask of `id`'s Needs you waits in: the Job below `id` whose row it is in `id`'s queue, else `id` itself. `item`
    /// is the row's id, or the bare call of an `ask:` or `perm:` row. The Job that owns the ask is the one that settles it: its
    /// round is in that Job's `waiting_for`, and Fleet finds the item to answer or remove under that Job only.
    pub(super) fn ask_owner(&self, id: &str, item: &str, cx: &gpui::App) -> String {
        self.needs_of(id, cx)
            .and_then(|view| view.sections.iter().flat_map(|section| &section.rows).find(|row| row.id == item || super::one_ask::call_of(&row.id) == Some(item)))
            .and_then(|row| row.from.as_ref())
            .map_or_else(|| id.to_string(), |from| from.session_id.as_str().to_string())
    }

    /// The quiz rounds waiting on Job `job` and the Jobs below it, each one ask of the Needs you card (`one_ask.rs`), so a round
    /// stands alone at the card's height and never beside another ask.
    pub(super) fn quiz_asks(&self, job: &str, cx: &gpui::App) -> Vec<Queued> {
        let Some(view) = self.needs_of(job, cx).filter(|_| crate::switches::quizzes()) else { return Vec::new() };
        let hidden = self.dock_of(job).map(|dock| &dock.hidden);
        view.sections
            .iter()
            .flat_map(|section| &section.rows)
            .filter(|row| row.source == ipc::WaitingSource::Quiz && !hidden.is_some_and(|hidden| hidden.contains(&row.id)))
            .map(|row| {
                let from = row.from.as_ref().map(|from| (from.session_id.as_str().to_string(), from.title.clone()));
                let owner = from.as_ref().map_or_else(|| job.to_string(), |(owner, _)| owner.clone());
                let item = Item { job: owner, id: row.id.clone(), kind: Kind::Quiz, name: row.text.clone(), since: row.since.as_str().to_string(), for_line: None, revision: None, send_back: false, read: false, artifact: None };
                Queued { item, from }
            })
            .collect()
    }

    /// A round in the Needs you card: its name and dots, the question in front, its options and note, then its buttons.
    pub(super) fn quiz_in_card(&self, id: &SharedString, item: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let (card, questions) = self.quiz_card(id, item, cx)?;
        let deck = self.deck(id, item, &questions, true, false, Source::Quiz(Rc::new(card)), look, cx);
        Some(div().flex().flex_col().gap(look.length(token::SPACE_3)).children(deck.stepper).children(deck.head).child(deck.body).children(deck.foot).into_any_element())
    }

    /// A number pressed on the card while a round is in front: that option of the question in front, Other one past the last,
    /// or a choice of the round's end.
    pub(super) fn quiz_digit(&mut self, id: &str, item: &str, n: usize, add: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((_, questions)) = self.quiz_card(id, item, cx) else { return false };
        self.deck_digit(item, &questions, false, n, add, window, cx);
        true
    }

    /// Discuss and More like this at the left, Skip question and the primary press at the right.
    pub(super) fn deck_buttons(&self, id: &SharedString, key: &str, source: &Source, b: Buttons, look: &Look, cx: &Context<Self>) -> AnyElement {
        let quiz = matches!(source, Source::Quiz(_));
        let (front, total) = (b.front, b.total);
        let discuss = quiz.then(|| {
            let deck_key = key.to_string();
            let lit = b.talking;
            labelled(
                lit_button(look, SharedString::from(format!("answer-discuss:{key}")), "Discuss", lit, if lit { "Put the talk away" } else { "Talk about this question" })
                    .on_click(cx.listener(move |this, _, window, cx| this.deck_discuss(&deck_key, front, total, window, cx))),
                Role::Button,
                if lit { "Discuss, on" } else { "Discuss" },
            )
        });
        // Explain, beside Discuss: on a round it opens the round's own talk, on any other question a talk of its own.
        let explain = {
            let item = match source {
                Source::Quiz(_) => Some(key.to_string()),
                Source::Call(call) => Some(format!("ask:{call}")),
                Source::Lapsed(item) | Source::Waiting(item) => Some(item.clone()),
            };
            let mut ask = self.explain_ask(super::explain::deck_key(key, front), b.question.clone(), self.ask_owner(id, key, cx), item, cx);
            ask.own_talk = quiz;
            let deck_key = key.to_string();
            labelled(
                pressed(super::explain::small_button(look, SharedString::from(format!("answer-explain:{key}")), Tone::Secondary), cx, move |this, window, cx| {
                    this.explain(ask.clone(), window, cx);
                    let talking = this.shown.as_ref().and_then(|shown| this.dock_of(shown)).and_then(|dock| dock.decks.get(&deck_key)).and_then(|deck| deck.talking);
                    if quiz && talking != Some(front) {
                        this.deck_discuss(&deck_key, front, total, window, cx);
                    }
                }),
                Role::Button,
                "Explain",
            )
        };
        let more = quiz.then(|| {
            let deck_key = key.to_string();
            let lit = b.more;
            labelled(
                lit_button(look, SharedString::from(format!("answer-more:{key}")), "More like this", lit, if lit { "Asked for more like this" } else { "Ask for more like this" })
                    .on_click(cx.listener(move |this, _, _, cx| this.deck_more(&deck_key, front, total, cx))),
                Role::Button,
                if lit { "More like this, on" } else { "More like this" },
            )
        });
        let skip = (b.skip != Skip::Never).then(|| {
            let (skip_id, skip_key, skip_source, whole) = (id.clone(), key.to_string(), source.clone(), b.skip == Skip::Whole);
            // A question's Skip refuses it, which crosses to the Job's Mac; a waiting item's puts it away, which does not.
            let away = if matches!(source, Source::Waiting(_)) { self.off_shown(cx) } else { None };
            labelled(
                super::acts::gated(button(look, SharedString::from(format!("answer-skip:{key}")), "Skip question", Tone::Ghost, false, None, true).px(look.length(token::SPACE_2)).tooltip(tip("Skip question, \u{2325}X")), away).on_click(cx.listener(
                    move |this, _, window, cx| {
                        if whole {
                            this.deck_skip(&skip_id, &skip_source, window, cx)
                        } else {
                            this.deck_skip_question(&skip_key, front, total, cx)
                        }
                    },
                )),
                Role::Button,
                "Skip question",
            )
        });
        let dismiss = quiz.then(|| {
            let (dismiss_id, dismiss_source) = (id.clone(), source.clone());
            labelled(
                button(look, SharedString::from(format!("answer-dismiss:{key}")), "Dismiss", Tone::Ghost, false, None, true)
                    .px(look.length(token::SPACE_2))
                    .tooltip(tip("End the quiz without answering"))
                    .on_click(cx.listener(move |this, _, window, cx| this.deck_skip(&dismiss_id, &dismiss_source, window, cx))),
                Role::Button,
                "Dismiss",
            )
        });
        let primary = {
            let (go_id, go_key, go_source, go_answers, ready) = (id.clone(), key.to_string(), source.clone(), b.answers.clone(), b.ready);
            labelled(
                button(look, SharedString::from(format!("answer-go:{key}")), b.primary, Tone::Primary, false, None, ready).tooltip(tip(format!("{}, \u{2325}\u{21b5}", b.primary))).when(ready, |button| {
                    button.on_click(cx.listener(move |this, _, window, cx| this.deck_primary(&go_id, &go_key, &go_source, go_answers.clone(), total, front, window, cx)))
                }),
                Role::Button,
                b.primary,
            )
        };
        // Four buttons share one line of the panel, so the gaps are the small ones and the borderless Skip is padded less. In a
        // narrow card the right group wraps under the left, never past the card's edge.
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .child(div().flex().items_center().gap(look.length(token::SPACE_1)).children(discuss).child(explain).children(more))
            .child(div().flex().items_center().gap(look.length(token::SPACE_1)).ml_auto().children(dismiss).children(skip).child(primary))
            .into_any_element()
    }

    /// The band of a quiz card: its name, and the round's dots at the right.
    pub(super) fn quiz_band(&self, card: &QuizCard, dots: AnyElement, look: &Look) -> AnyElement {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(card.band())),
            )
            .child(dots)
            .into_any_element()
    }

    /// A question's talk, oldest first, then what Explain asked on it, and while it is open a box to reply in.
    pub(super) fn quiz_talk(&self, id: &SharedString, key: &str, front: usize, card: &QuizCard, open: bool, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let explained = self.explained(&super::explain::deck_key(key, front));
        let mut lines: Vec<(Said, String)> = card.talks.get(front).cloned().unwrap_or_default();
        lines.extend(explained.into_iter().flat_map(|held| held.lines.iter().cloned()));
        if lines.is_empty() && !open {
            return None;
        }
        let reply = open
            .then(|| self.box_of(&format!("dtalk:{key}:{front}"), Mode::Note, "Reply", look, cx))
            .flatten()
            .map(|boxed| {
                let (say_id, say_key, say_round, say_question) = (id.clone(), key.to_string(), card.round.clone(), card.ids.get(front).cloned().unwrap_or_default());
                div()
                    .w_full()
                    .child(boxed)
                    .capture_action(cx.listener(move |this, action: &gpui_component::input::Enter, window, cx| {
                        if action.secondary {
                            return;
                        }
                        cx.stop_propagation();
                        this.deck_say(&say_id, &say_key, &say_round, &say_question, front, window, cx);
                    }))
                    .into_any_element()
            });
        let waiting = explained.is_some_and(|held| held.waiting);
        Some(talk(look, SharedString::from(format!("talk:{key}")), explained.and_then(|held| held.with.as_deref()), &lines, waiting, reply))
    }

    /// The step after the last question: keep going, wrap up or his own words.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn round_end(
        &self,
        id: &SharedString,
        key: &str,
        card: &QuizCard,
        source: &Source,
        deck: &Deck,
        total: usize,
        answers: Vec<(String, Vec<String>)>,
        dots: AnyElement,
        look: &Look,
        cx: &Context<Self>,
    ) -> Pinned {
        let target = self.is_target(&format!("question:{key}"));
        let order = card.end_order();
        let other_on = deck.end_pick == Some(2);
        let typed = other_on.then(|| self.box_of(&format!("dock:{key}:end"), Mode::Note, "Other", look, cx)).flatten();
        let words = if other_on { self.typed_in(&format!("dock:{key}:end"), Mode::Note, cx) } else { String::new() };
        let ready = !deck.sending && deck.end_pick.is_some() && (!other_on || !words.trim().is_empty());
        let left = card.left.join(", ");
        let costs = {
            let keep = if left.is_empty() { "The agent asks what it still needs".to_string() } else { format!("Next round: {left}") };
            let wrap = if left.is_empty() { "The quiz ends".to_string() } else { "The quiz ends; what is left is marked not settled".to_string() };
            if card.wrap_pick { [wrap, keep] } else { [keep, wrap] }
        };
        let row = |n: usize, label: &str, cost: &str, chip: Option<&str>| {
            let deck_key = key.to_string();
            labelled(
                self.choice_row(format!("answer:{key}:end:{n}"), n + 1, label, cost, deck.end_pick == Some(n), false, chip, look)
                    .on_click(cx.listener(move |this, _, window, cx| this.deck_end_pick(&deck_key, n, window, cx))),
                Role::RadioButton,
                label.to_string(),
            )
            .into_any_element()
        };
        let options = labelled(
            div()
                .id(SharedString::from(format!("options:{key}:end")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .child(row(0, order[0], &costs[0], Some("My pick")))
                .child(row(1, order[1], &costs[1], None))
                .child(row(2, "Other", "", target.then_some("\u{2325}E"))),
            Role::Group,
            "Options",
        );
        let question = format!("Round {} sent. Keep going, or wrap up?", card.number);
        let head = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(
                div()
                    .text_size(look.length(token::TEXT_BASE))
                    .line_height(look.length(token::LEADING_BASE))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(question.clone())),
            )
            .children((!card.left.is_empty()).then(|| {
                div()
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_SUBTLE))
                    .child(SharedString::from(format!("Left to settle: {}", card.left.join(", "))))
            }))
            .into_any_element();
        let front = total.saturating_sub(1);
        if let Some(page) = self.pages.get(id) {
            let (go_id, go_key, go_source, go_answers) = (id.clone(), key.to_string(), source.clone(), answers.clone());
            let other_key = key.to_string();
            page.keys.set(
                &format!("question:{key}"),
                Some(Card {
                    at: usize::MAX / 2,
                    kind: "Question".into(),
                    title: question.clone(),
                    yes: ready.then(|| -> (String, Run) { ("Go on".into(), Rc::new(move |this, window, cx| this.deck_primary(&go_id, &go_key, &go_source, go_answers.clone(), total, front, window, cx))) }),
                    change: Some(("Other".into(), Rc::new(move |this, window, cx| this.deck_end_pick(&other_key, 2, window, cx)))),
                    send_back: None,
                    no: None,
                }),
            );
        }
        let primary = {
            let (go_id, go_key, go_source) = (id.clone(), key.to_string(), source.clone());
            labelled(
                button(look, SharedString::from(format!("answer-go:{key}")), "Go on", Tone::Primary, false, None, ready).tooltip(tip("Go on, \u{2325}\u{21b5}")).when(ready, |button| {
                    button.on_click(cx.listener(move |this, _, window, cx| this.deck_primary(&go_id, &go_key, &go_source, answers.clone(), total, front, window, cx)))
                }),
                Role::Button,
                "Go on",
            )
        };
        let said = self.dock_of(id).and_then(|dock| dock.said.get(&format!("question:{key}")).cloned());
        let body = labelled(
            div()
                .id(SharedString::from(format!("deck:{key}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_4))
                .child(options)
                .children(typed)
                .children(said.map(|why| super::acts::refusal(look, key, why))),
            Role::Group,
            question,
        )
        .into_any_element();
        let foot = div().w_full().flex().items_center().child(div().ml_auto().child(primary)).id(SharedString::from(format!("answers:{key}")));
        Pinned {
            stepper: Some(self.quiz_band(card, dots, look)),
            head: Some(head),
            body,
            foot: Some(labelled(super::acts::gated(foot, self.off_shown_to("/sessions/quiz/answer", cx)), Role::Toolbar, "Answers").into_any_element()),
        }
    }

    /// The round-end option at `n` is the one he means; Other opens its box.
    pub(super) fn deck_end_pick(&mut self, key: &str, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        // Read as kept: `deck_of` with a count of 0 would cut every question's picks before the round is sent.
        let mut deck = self.dock_of(&id).and_then(|dock| dock.decks.get(key).cloned()).unwrap_or_default();
        deck.end_pick = Some(n);
        if let Some(dock) = self.dock_mut() {
            dock.decks.insert(key.to_string(), deck);
        }
        self.aim(&format!("question:{key}"));
        if n == 2 {
            self.open_box(SHEET, &format!("dock:{key}:end"), Mode::Note, "", window, cx);
            self.aim(&format!("question:{key}"));
        }
        cx.notify();
    }

    /// Leave a question and go on to the next; nothing of it is sent as chosen.
    pub(super) fn deck_skip_question(&mut self, key: &str, front: usize, total: usize, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let mut deck = self.deck_of(&id, key, total);
        deck.skipped[front] = true;
        deck.picked[front].clear();
        deck.other[front] = false;
        deck.talking = None;
        deck.front = if front + 1 < total { front + 1 } else { front };
        if let Some(dock) = self.dock_mut() {
            dock.decks.insert(key.to_string(), deck);
        }
        self.aim(&format!("question:{key}"));
        cx.notify();
    }

    /// More like this is on or off for a question. It never answers it.
    pub(super) fn deck_more(&mut self, key: &str, front: usize, total: usize, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let mut deck = self.deck_of(&id, key, total);
        deck.more[front] = !deck.more[front];
        if let Some(dock) = self.dock_mut() {
            dock.decks.insert(key.to_string(), deck);
        }
        // The quiz's page draws the same toggle on the question's row.
        self.blocks_worlds(cx);
        self.aim(&format!("question:{key}"));
        cx.notify();
    }

    /// Open the talk in place on the question in front, or put it away.
    pub(super) fn deck_discuss(&mut self, key: &str, front: usize, total: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let mut deck = self.deck_of(&id, key, total);
        let open = deck.talking != Some(front);
        deck.talking = open.then_some(front);
        if let Some(dock) = self.dock_mut() {
            dock.decks.insert(key.to_string(), deck);
        }
        if open {
            self.open_box(SHEET, &format!("dtalk:{key}:{front}"), Mode::Note, "", window, cx);
        }
        self.aim(&format!("question:{key}"));
        cx.notify();
    }

    /// The press behind the primary button and its key: the next question, the round-end step, or the post.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn deck_primary(&mut self, id: &SharedString, key: &str, source: &Source, answers: Vec<(String, Vec<String>)>, total: usize, front: usize, window: &mut Window, cx: &mut Context<Self>) {
        let deck = self.deck_of(id, key, total);
        if deck.ending {
            self.deck_answer(id, key, source, answers, window, cx);
        } else if front + 1 < total {
            self.deck_front(key, total, front + 1, cx);
        } else if matches!(source, Source::Quiz(_)) {
            let mut deck = deck;
            deck.ending = true;
            deck.talking = None;
            if let Some(dock) = self.dock_mut() {
                dock.decks.insert(key.to_string(), deck);
            }
            self.aim(&format!("question:{key}"));
            cx.notify();
        } else if (0..total).all(|at| deck.skipped[at]) {
            self.deck_skip(id, source, window, cx);
        } else {
            self.deck_answer(id, key, source, answers, window, cx);
        }
    }

    /// His words on a question go to the agent; the box empties and the reply comes back into the talk.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn deck_say(&mut self, id: &SharedString, key: &str, round: &str, question: &str, front: usize, window: &mut Window, cx: &mut Context<Self>) {
        let box_key = format!("dtalk:{key}:{front}");
        let text = self.typed_in(&box_key, Mode::Note, cx).trim().to_string();
        if text.is_empty() {
            return;
        }
        let owner = self.ask_owner(id, key, cx);
        let body = ipc::encode(&ipc::DiscussQuizQuestion { session_id: ipc::SessionId::carried(owner), round: round.to_string(), question: question.to_string(), text }).map_err(|why| format!("{why:?}"));
        let said_key = format!("question:{key}");
        self.post_with(
            id.clone(),
            "/sessions/quiz/discuss",
            body,
            move |this, why, cx| {
                if let Some(dock) = this.dock_mut() {
                    dock.said.insert(said_key, why);
                }
                cx.notify();
            },
            window,
            cx,
        );
        let area = self.shown.as_ref().and_then(|shown| self.pages.get(shown)).and_then(|page| page.cards.boxes.get(&format!("{box_key}:{:?}", Mode::Note)).cloned());
        if let Some(area) = area {
            area.update(cx, |area, cx| area.set_value("", window, cx));
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui::{AppContext as _, Entity, Role, TestAppContext, VisualTestContext};

    use super::super::deck::Source;
    use super::super::parts_fold::{drawn, redraw};
    use super::super::JobView;

    /// A Job on the mock scenario that waits a quiz round on it, with the round's card drawn.
    fn open_round<'a>(cx: &'a mut TestAppContext) -> (Entity<JobView>, &'a mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let jobs = crate::mock::jobs("needs-quiz").expect("the fixture decodes");
        let threads = crate::mock::threads("needs-quiz").expect("the threads decode");
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&jobs, cx));
        let (view, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
        list.update(cx, |list, cx| list.open("mock-02".to_string().into(), cx));
        redraw(cx);
        (view, cx)
    }

    /// A round a Job below asks stands in its starter's queue as a row marked `from`: the starter's card draws it from the
    /// asking Job's record, and answers it in that Job, not blank and not in the starter.
    #[gpui::test]
    fn a_round_a_started_job_asks_is_read_from_that_job(cx: &mut TestAppContext) {
        let (view, cx) = open_round(cx);
        let key = "quiz:first-mate-2";
        let (own, from_below, answered_in) = view.update(cx, |view, cx| {
            let mut joined = view.needs_of("mock-02", cx).expect("the round's Job has its Needs you").clone();
            for row in joined.sections.iter_mut().flat_map(|section| section.rows.iter_mut()) {
                row.from = Some(ipc::StartedFrom { session_id: ipc::SessionId::carried("mock-02"), title: "First mate".into() });
            }
            view.mock_needs.insert("mock-01".to_string(), joined);
            (view.quiz_card("mock-02", key, cx).is_some(), view.quiz_card("mock-01", key, cx).map(|(_, questions)| questions.len()), view.ask_owner("mock-01", key, cx))
        });
        assert!(own, "the Job's own round still draws");
        assert_eq!(from_below, Some(3), "the starter draws the round of the Job below it");
        assert_eq!(answered_in, "mock-02", "and answers it in the Job that asked");
    }

    /// The Job on screen over a Fleet that holds, for the first Job, a Needs you with one row the second Job asks.
    fn starter_over_fleet<'a>(
        cx: &'a mut TestAppContext,
    ) -> (Entity<JobView>, Entity<crate::jobs::JobsList>, Entity<crate::fleet::FleetConnection>, &'a mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let jobs = crate::mock::jobs("needs-quiz").expect("the fixture decodes");
        let threads = crate::mock::threads("needs-quiz").expect("the threads decode");
        let fleet = cx.new(crate::fleet::FleetConnection::idle);
        let list = cx.new(|cx| crate::jobs::JobsList::mock_over(&jobs, fleet.clone(), cx));
        let (view, cx) = cx.add_window_view({
            let (list, threads) = (list.clone(), threads.clone());
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
        list.update(cx, |list, cx| list.open("mock-01".to_string().into(), cx));
        redraw(cx);
        (view, list, fleet, cx)
    }

    /// The round of a Job below settles: only that Job's own list moves, and the starter's Needs you, which holds the Job's row,
    /// is read again all the same.
    #[gpui::test]
    fn a_round_settling_below_reads_the_starters_needs_you_again(cx: &mut TestAppContext) {
        let (view, list, fleet, cx) = starter_over_fleet(cx);
        let wire = r#"{"session_id":"mock-01","sections":[{"kind":"questions","label":"Questions","rows":[{"id":"quiz:first-mate-2","source":"quiz","text":"Quiz: First mate, round 2","since":"2026-11-30T09:12:00Z","glyph":{"kind":"question","said":"Question"},"act":{"kind":"none"},"dismiss":"plain","from":{"session_id":"mock-02","title":"First mate"}}]}],"fold":true,"review_in_band":false,"glyphs":[]}"#;
        let held: ipc::NeedsYou = ipc::decode("NeedsYou", wire.as_bytes()).expect("the view decodes");
        let key_now = |view: &Entity<JobView>, cx: &mut VisualTestContext| {
            view.read_with(cx, |view, cx| {
                let record = view.record("mock-01", cx).expect("the starter's record").clone();
                view.needs_read_key("mock-01", &record, cx)
            })
        };
        let first = key_now(&view, cx);
        assert!(first.below.is_empty(), "no view is held, so no Job below is named yet");
        let below = list.read_with(cx, |list, _| list.record("mock-02").expect("the Job below").waiting_for.clone());
        assert!(!below.is_empty(), "the Job below holds the round");
        let read_for = crate::fleet::NeedsKey { own: first.own.clone(), below: vec![("mock-02".to_string(), below)] };
        fleet.update(cx, |fleet, _| fleet.hold_needs("mock-01", held, read_for));
        let key = key_now(&view, cx);
        assert!(fleet.read_with(cx, |fleet, _| fleet.held().needs_current("mock-01", &key)), "read for the lists as they stand");

        // The round settles in the Job below: its record loses the round, and the starter's record is the same.
        let mut records = crate::mock::jobs("needs-quiz").expect("the fixture decodes");
        records.iter_mut().find(|job| job.id.as_str() == "mock-02").expect("the Job below").waiting_for.clear();
        list.update(cx, |list, cx| list.replace_records(records, cx));
        let key = key_now(&view, cx);
        assert_eq!(key.own, first.own, "the starter's own list did not move");
        assert!(!fleet.read_with(cx, |fleet, _| fleet.held().needs_current("mock-01", &key)), "the view held is no longer the one Fleet would give");
    }

    /// A stand-in Fleet that refuses every POST with `code`, and answers a read `{}`.
    fn refusing_fleet(code: &'static str) -> u16 {
        recording_fleet(code).0
    }

    /// The same, and what it was asked: each POST's route and body, in order.
    fn recording_fleet(code: &'static str) -> (u16, std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>) {
        use std::io::{BufRead, BufReader, Read, Write};
        let posted = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = posted.clone();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("its address").port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let log = log.clone();
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().expect("the stream"));
                    let mut first = String::new();
                    if reader.read_line(&mut first).is_err() {
                        return;
                    }
                    let mut length = 0usize;
                    let mut line = String::new();
                    while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                            length = value.trim().parse().unwrap_or(0);
                        }
                        line.clear();
                    }
                    let mut sent = vec![0u8; length];
                    let _ = reader.read_exact(&mut sent);
                    let route = first.split_whitespace().nth(1).unwrap_or_default().split('?').next().unwrap_or_default().to_string();
                    let session = first.split("session_id=").nth(1).and_then(|rest| rest.split(['&', ' ']).next()).unwrap_or("mock-02").to_string();
                    let (status, answer) = if first.starts_with("POST") {
                        log.lock().expect("the log").push((route.clone(), String::from_utf8_lossy(&sent).to_string()));
                        let error = ipc::WireError::raised(code, "nothing is waiting under that item. It was settled already, or the job stopped waiting", ipc::RunId::carried("run"));
                        ("409 Conflict", ipc::encode(&error).expect("the error encodes"))
                    } else {
                        // A read a Job keeps asking is told in shape; one with no shape here is named, not looped on.
                        let answer = match route.as_str() {
                            "/watches" => format!(r#"{{"session_id":"{session}","watches":[]}}"#),
                            "/sessions/graphs" => format!(r#"{{"session_id":"{session}","graphs":[],"feeds":[]}}"#),
                            "/settings" => r#"{"path":"/tmp/settings.json","refused":null,"settings":[]}"#.to_string(),
                            other => {
                                eprintln!("stand-in Fleet read: {other}");
                                "{}".to_string()
                            }
                        };
                        ("200 OK", answer)
                    };
                    let mut stream = stream;
                    let _ = write!(stream, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}", answer.len());
                });
            }
        });
        (port, posted)
    }

    /// Dismiss on the round of the open Job, against a Fleet that refuses it with `code`: whether the row is put away here.
    fn dismissed_against(cx: &mut TestAppContext, code: &'static str) -> bool {
        let (view, list, fleet, cx) = starter_over_fleet(cx);
        let port = refusing_fleet(code);
        fleet.update(cx, |fleet, cx| fleet.connect_at(port, cx));
        list.update(cx, |list, cx| list.open("mock-02".to_string().into(), cx));
        redraw(cx);
        let key = "quiz:first-mate-2";
        let card = view.read_with(cx, |view, cx| view.quiz_card("mock-02", key, cx).expect("the round is waiting on the Job").0);
        view.update_in(cx, |view, window, cx| view.deck_skip(&"mock-02".into(), &Source::Quiz(Rc::new(card)), window, cx));
        for _ in 0..50 {
            cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        view.read_with(cx, |view, _| view.pages.get("mock-02").is_some_and(|page| page.dock.hidden.contains(key)))
    }

    /// Fleet says nothing is waiting under the round (settled below already): the card leaves, as Dismiss meant it to.
    #[gpui::test]
    fn dismissing_a_round_already_settled_puts_its_row_away(cx: &mut TestAppContext) {
        assert!(dismissed_against(cx, "fleet.session_waiting_unheld"));
    }

    /// Any other refusal keeps the row: Fleet did not say the round is gone.
    #[gpui::test]
    fn dismissing_a_round_another_refusal_keeps_its_row(cx: &mut TestAppContext) {
        assert!(!dismissed_against(cx, "fleet.some_other_refusal"));
    }

    /// A question the second Job asked stands in the first Job's Needs you as a row marked `from`. The first Job is on screen, a
    /// stand-in Fleet refuses what is sent with `code`, and `act` is his press on the row. What the Fleet was sent, whether the
    /// row is put away, and whether Fleet's words stand under it.
    fn started_row_acted(
        cx: &mut TestAppContext,
        code: &'static str,
        act: impl FnOnce(&mut JobView, &mut gpui::Window, &mut gpui::Context<JobView>) + 'static,
    ) -> (Vec<(String, String)>, bool, bool) {
        let row = r#"{"id":"later-1","source":"agent","text":"Can your build move onto main now?","since":"2026-11-30T09:12:00Z","glyph":{"kind":"question","said":"Question"},"act":{"kind":"none"},"dismiss":"plain","from":{"session_id":"mock-02","title":"First mate"}}"#;
        started_asking(cx, code, "later-1", row, act)
    }

    /// The same for a row of any kind: `row` is its wire, `id` its id.
    fn started_asking(
        cx: &mut TestAppContext,
        code: &'static str,
        id: &'static str,
        row: &str,
        act: impl FnOnce(&mut JobView, &mut gpui::Window, &mut gpui::Context<JobView>) + 'static,
    ) -> (Vec<(String, String)>, bool, bool) {
        let (view, _list, fleet, cx) = starter_over_fleet(cx);
        let wire = format!(r#"{{"session_id":"mock-01","sections":[{{"kind":"questions","label":"Questions","rows":[{row}]}}],"fold":true,"review_in_band":false,"glyphs":[]}}"#);
        let held: ipc::NeedsYou = ipc::decode("NeedsYou", wire.as_bytes()).expect("the view decodes");
        let (port, posted) = recording_fleet(code);
        fleet.update(cx, |fleet, cx| {
            fleet.hold_needs("mock-01", held, crate::fleet::NeedsKey::default());
            fleet.connect_at(port, cx);
        });
        redraw(cx);
        view.update_in(cx, |view, window, cx| act(view, window, cx));
        for _ in 0..50 {
            cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let (hidden, said) = view.read_with(cx, |view, _| {
            let dock = &view.pages.get("mock-01").expect("the Job is open").dock;
            (dock.hidden.contains(id), dock.said.keys().any(|key| key.ends_with(id)))
        });
        let posted = posted.lock().expect("the log").clone();
        (posted, hidden, said)
    }


    fn answered_by_deck(view: &mut JobView, window: &mut gpui::Window, cx: &mut gpui::Context<JobView>) {
        view.deck_answer(&"mock-01".into(), "later-1", &Source::Waiting("later-1".into()), vec![("Can your build move onto main now?".into(), vec!["Later".into()])], window, cx);
    }

    fn answered_by_button(view: &mut JobView, window: &mut gpui::Window, cx: &mut gpui::Context<JobView>) {
        view.answer_row("later-1", 0, window, cx);
    }

    fn removed_by_deck(view: &mut JobView, window: &mut gpui::Window, cx: &mut gpui::Context<JobView>) {
        view.deck_skip(&"mock-01".into(), &Source::Waiting("later-1".into()), window, cx);
    }

    fn removed_by_row(view: &mut JobView, window: &mut gpui::Window, cx: &mut gpui::Context<JobView>) {
        view.dismiss_row("later-1", None, false, window, cx);
    }

    /// An answer or a removal of a row a started Job asked goes under that Job, not under the Job he is looking at.
    #[gpui::test]
    fn a_started_jobs_waiting_row_is_answered_and_removed_under_that_job(cx: &mut TestAppContext) {
        type Act = fn(&mut JobView, &mut gpui::Window, &mut gpui::Context<JobView>);
        let acts: [(&str, &str, Act); 4] = [
            ("answered by the deck", "/sessions/waiting/answer", answered_by_deck),
            ("answered by a button", "/sessions/waiting/answer", answered_by_button),
            ("removed by the deck", "/sessions/waiting/dismiss", removed_by_deck),
            ("removed from the list", "/sessions/waiting/dismiss", removed_by_row),
        ];
        for (what, route, act) in acts {
            let (posted, ..) = started_row_acted(cx, "fleet.some_other_refusal", act);
            // Other acts of the Job's page go to Fleet too, so the one asked for is found by its route.
            let (_, body) = posted.iter().find(|(sent_to, _)| sent_to == route).unwrap_or_else(|| panic!("{what}: {route} was not sent, only {:?}", posted.iter().map(|(route, _)| route).collect::<Vec<_>>()));
            assert!(body.contains(r#""session_id":"mock-02""#), "{what}: sent under {body}");
            assert!(!body.contains(r#""session_id":"mock-01""#), "{what}: sent under {body}");
        }
    }

    /// Fleet finds nothing waiting under a started Job's row: it is no longer waiting anywhere, so it leaves his screen and no
    /// red line stands under it.
    #[gpui::test]
    fn a_row_nothing_waits_under_any_more_is_put_away_when_answered_or_removed(cx: &mut TestAppContext) {
        type Act = fn(&mut JobView, &mut gpui::Window, &mut gpui::Context<JobView>);
        let acts: [(&str, Act); 4] = [("answered by the deck", answered_by_deck), ("answered by a button", answered_by_button), ("removed by the deck", removed_by_deck), ("removed from the list", removed_by_row)];
        for (what, act) in acts {
            let (_, hidden, said) = started_row_acted(cx, "fleet.session_waiting_unheld", act);
            assert!(hidden, "{what}: the row is gone");
            assert!(!said, "{what}: no refusal is drawn");
        }
    }

    /// A walk a started Job showed stands in the parent's Needs you as one of its rows. His × on it goes under the Job that showed it,
    /// and where that Job has none waiting any more the row goes without a red line.
    #[gpui::test]
    fn a_walk_a_started_job_showed_is_removed_under_that_job_and_goes_when_nothing_waits(cx: &mut TestAppContext) {
        let walk = r#"{"id":"walk:armada://walk/docsIndex","source":"walk","text":"Documents written as blocks","since":"2026-11-30T09:12:00Z","glyph":{"kind":"walk","said":"Opens the walk"},"act":{"kind":"walk","url":"armada://walk/docsIndex"},"dismiss":"plain","from":{"session_id":"mock-02","title":"Block schema and the first six blocks"}}"#;
        let remove = |view: &mut JobView, window: &mut gpui::Window, cx: &mut gpui::Context<JobView>| view.dismiss_row("walk:armada://walk/docsIndex", None, false, window, cx);
        let (posted, hidden, _) = started_asking(cx, "fleet.some_other_refusal", "walk:armada://walk/docsIndex", walk, remove);
        let (_, body) = posted.iter().find(|(route, _)| route == "/sessions/waiting/dismiss").expect("the removal was sent");
        assert!(body.contains(r#""session_id":"mock-02""#), "sent under the Job that showed it: {body}");
        assert!(!hidden, "another refusal puts it back");
        let (_, hidden, said) = started_asking(cx, "fleet.session_waiting_unheld", "walk:armada://walk/docsIndex", walk, remove);
        assert!(hidden && !said, "nothing waits under it any more: it goes, and no refusal stands under it");
    }

    /// The first Job on screen over a Fleet that holds, for it, a Needs you of this one row, with nothing else waiting on it, and for
    /// the second Job a thread holding `card`, a build to try. The stand-in Fleet refuses what is sent with `code`.
    fn alone_over_fleet<'a>(cx: &'a mut TestAppContext, code: &'static str, section: &str, row: &str, cards: &[(&str, &str)]) -> (Entity<JobView>, std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>, &'a mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let mut jobs = crate::mock::jobs("needs-quiz").expect("the fixture decodes");
        let threads = crate::mock::threads("needs-quiz").expect("the threads decode");
        // A Job below that the fixture does not hold is the second one under another name and id.
        for (job, _) in cards {
            if jobs.iter().any(|one| one.id.as_str() == *job) {
                continue;
            }
            let mut more = jobs.iter().find(|one| one.id.as_str() == "mock-02").expect("the second Job").clone();
            more.id = ipc::SessionId::carried(job.to_string());
            jobs.push(more);
        }
        // A Job offering a build holds the row that says so, as Fleet's record of it does.
        for (job, _) in cards.iter().filter(|(_, card)| card.contains("ready_to_try")) {
            let waiting = format!(r#"{{"id":"try:{job}","text":"Ready to try","since":"2026-12-04T09:00:00Z","source":"ready_to_try"}}"#);
            let waiting: ipc::WaitingItem = ipc::decode("WaitingItem", waiting.as_bytes()).expect("the row decodes");
            jobs.iter_mut().filter(|one| one.id.as_str() == *job).for_each(|one| one.waiting_for = vec![waiting.clone()]);
        }
        let fleet = cx.new(crate::fleet::FleetConnection::idle);
        let list = cx.new(|cx| crate::jobs::JobsList::mock_over(&jobs, fleet.clone(), cx));
        // Drawn under the label root, so the book of what was drawn is cleared each frame and a test can ask that nothing is.
        let (root, cx) = cx.add_window_view({
            let (list, threads) = (list.clone(), threads.clone());
            move |window, cx| super::super::parts_fold::Rooted::of(cx.new(|cx| JobView::new(list, Some(threads), window, cx)))
        });
        let view = root.read_with(cx, |root, _| root.view());
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
        list.update(cx, |list, cx| list.open("mock-01".to_string().into(), cx));
        redraw(cx);
        jobs.iter_mut().filter(|one| one.id.as_str() == "mock-01").for_each(|one| one.waiting_for.clear());
        list.update(cx, |list, cx| list.replace_records(jobs, cx));
        let wire = format!(r#"{{"session_id":"mock-01","sections":[{{"kind":"{section}","label":"{section}","rows":[{row}]}}],"fold":true,"review_in_band":true,"glyphs":[]}}"#);
        let held: ipc::NeedsYou = ipc::decode("NeedsYou", wire.as_bytes()).expect("the view decodes");
        let (port, posted) = recording_fleet(code);
        // A Job's thread holds each card given for it, in the order given.
        let mut below: Vec<ipc::JobThread> = Vec::new();
        for (job, card) in cards {
            let item = ipc::decode::<ipc::ThreadItem>("item", card.as_bytes()).expect("the card decodes");
            match below.iter_mut().find(|thread| thread.session_id.as_str() == *job) {
                Some(thread) => thread.items.push(item),
                None => {
                    let mut thread = crate::mock::threads("needs-quiz").expect("the threads decode").get("mock-02").expect("the second Job's thread").clone();
                    thread.session_id = ipc::SessionId::carried(job.to_string());
                    thread.items = vec![item];
                    thread.older = None;
                    below.push(thread);
                }
            }
        }
        // The view is held as read for the Job's list as it stands now, so the card and the list tell one story.
        let mut read_for = view.read_with(cx, |view, cx| {
            let record = view.record("mock-01", cx).expect("the starter's record").clone();
            view.needs_read_key("mock-01", &record, cx)
        });
        // A row of the Job below was read for that Job's own list too.
        if row.contains(r#""from""#) {
            read_for.below = list.read_with(cx, |list, _| {
                ["mock-02"].into_iter().chain(cards.iter().map(|(job, _)| *job).filter(|job| *job != "mock-02")).filter_map(|job| list.record(job).map(|record| (job.to_string(), record.waiting_for.clone()))).collect()
            });
        }
        fleet.update(cx, |fleet, cx| {
            fleet.hold_needs("mock-01", held, read_for);
            fleet.hold_threads(below);
            fleet.connect_at(port, cx);
        });
        redraw(cx);
        (view, posted, cx)
    }

    fn pressed(cx: &mut VisualTestContext, role: Role, name: &str) {
        let at = cx
            .update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().rev().find(|one| one.role == role && one.name == name).map(|one| one.bounds.center()))
            .unwrap_or_else(|| panic!("{name} is drawn"));
        cx.simulate_click(at, gpui::Modifiers::none());
        redraw(cx);
    }

    fn settle(cx: &mut VisualTestContext) {
        for _ in 0..50 {
            cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// A Job whose only wait is a Job it started offering a build to try: the Needs you card holds that build, no list is drawn, a
    /// press on the folded band opens the card on it, and Looks good goes to Fleet under the Job that offered it.
    #[gpui::test]
    fn a_started_jobs_build_alone_is_the_card_and_looks_good_answers_under_that_job(cx: &mut TestAppContext) {
        let row = r#"{"id":"try:mock-02","source":"ready_to_try","text":"Ready to try","since":"2026-12-04T09:00:00Z","glyph":{"kind":"waiting","said":"Ready to try"},"act":{"kind":"none"},"dismiss":"plain","from":{"session_id":"mock-02","title":"Block schema and the first six blocks"}}"#;
        let card = r#"{"kind":"ready_to_try","id":"try:feature/blocks@t","at":"2026-12-04T09:00:00Z","offered_at":"2026-12-04T09:00:00Z","branch":"feature/blocks","tip":"t","about":"The first six blocks","in_build":true,"state":"open"}"#;
        // Fleet finds nothing waiting under the row once the answer is posted, so the row stays gone.
        let (view, posted, cx) = alone_over_fleet(cx, "fleet.session_waiting_unheld", "to_review", row, &[("mock-02", card)]);
        let queue = view.read_with(cx, |view, cx| view.ask_queue("mock-01", cx).into_iter().map(|one| (one.item.kind, one.item.job, one.item.id)).collect::<Vec<_>>());
        assert_eq!(queue, vec![(super::super::review::Kind::Build, "mock-02".to_string(), "try:feature/blocks@t".to_string())], "the one dot is the started Job's newest open build");
        assert!(!drawn(cx, Role::Region, "To review") && !drawn(cx, Role::Region, "Questions"), "no list is drawn");
        // Folded, the press on the band opens the card on that build.
        view.update_in(cx, |view, window, cx| view.fold_ask(true, window, cx));
        redraw(cx);
        assert!(!drawn(cx, Role::Article, "Build to try: The first six blocks"), "folded, the card is gone");
        pressed(cx, Role::Button, "Needs you");
        assert!(drawn(cx, Role::Article, "Build to try: The first six blocks"), "the press opens the card on the build");
        assert!(!drawn(cx, Role::Region, "To review"), "and no list with it");
        for answer in ["Looks good", "Ask for changes", "More"] {
            assert!(drawn(cx, Role::Button, answer), "{answer} is on the card");
        }
        pressed(cx, Role::Button, "Looks good");
        settle(cx);
        let posted = posted.lock().expect("the log").clone();
        let (_, body) = posted.iter().find(|(route, _)| route == super::super::ready_card::ANSWER_READY).unwrap_or_else(|| panic!("the answer was not sent: {posted:?}"));
        assert!(body.contains(r#""session_id":"mock-02""#) && !body.contains(r#""session_id":"mock-01""#), "sent under the Job that offered it: {body}");
        assert!(view.read_with(cx, |view, cx| view.ask_queue("mock-01", cx).is_empty()), "the build leaves the card at once");
    }

    /// The Needs you card on a started Job's build to try, over a Fleet that records what is posted.
    fn build_card_over_fleet(cx: &mut TestAppContext) -> (Entity<JobView>, std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>, &mut VisualTestContext) {
        let row = r#"{"id":"try:mock-02","source":"ready_to_try","text":"Ready to try","since":"2026-12-04T09:00:00Z","glyph":{"kind":"waiting","said":"Ready to try"},"act":{"kind":"none"},"dismiss":"plain","from":{"session_id":"mock-02","title":"Block schema and the first six blocks"}}"#;
        let card = r#"{"kind":"ready_to_try","id":"try:feature/blocks@t","at":"2026-12-04T09:00:00Z","offered_at":"2026-12-04T09:00:00Z","branch":"feature/blocks","tip":"t","about":"The first six blocks","in_build":true,"state":"open"}"#;
        let (view, posted, cx) = alone_over_fleet(cx, "fleet.session_waiting_unheld", "to_review", row, &[("mock-02", card)]);
        assert!(drawn(cx, Role::Article, "Build to try: The first six blocks"), "the card is on the build");
        (view, posted, cx)
    }

    /// Discuss on a build to try opens the talk under the card with its box taking the keys, and sends the Job nothing.
    #[gpui::test]
    fn discuss_on_a_build_to_try_opens_the_talk_with_nothing_sent(cx: &mut TestAppContext) {
        let (view, posted, cx) = build_card_over_fleet(cx);
        assert!(!drawn(cx, Role::TextInput, "Reply"), "no talk before the press");
        pressed(cx, Role::Button, "Discuss");
        settle(cx);
        assert!(drawn(cx, Role::TextInput, "Reply"), "the talk's box is under the card");
        let held = view.read_with(cx, |view, _| view.explained("ask:try:feature/blocks@t").map(|held| (held.lines.len(), held.waiting)));
        assert_eq!(held, Some((0, false)), "the talk holds no line and waits on nothing");
        assert!(!drawn(cx, Role::Status, "Explaining"), "nothing is on its way");
        assert!(cx.update(|window, cx| view.read(cx).explain_typing(window, cx)), "the box takes the keys");
        let posted = posted.lock().expect("the log").clone();
        assert!(!posted.iter().any(|(route, _)| route == super::super::composer::MESSAGE), "no message went: {posted:?}");
    }

    /// His question typed in Discuss's box goes to the Job that offered the build on Enter, naming the item on screen.
    #[gpui::test]
    fn discuss_sends_his_question_on_enter(cx: &mut TestAppContext) {
        let (view, posted, cx) = build_card_over_fleet(cx);
        pressed(cx, Role::Button, "Discuss");
        cx.simulate_input("Which blocks are new?");
        cx.simulate_keystrokes("enter");
        settle(cx);
        let posted = posted.lock().expect("the log").clone();
        let (_, body) = posted.iter().find(|(route, _)| route == super::super::composer::MESSAGE).unwrap_or_else(|| panic!("the question was not sent: {posted:?}"));
        assert!(body.contains("Which blocks are new?"), "his words as typed: {body}");
        assert!(!body.contains("Explain this in plain words"), "no Explain ask went with them: {body}");
        assert!(body.contains(r#""session_id":"mock-02""#), "sent to the Job that offered the build: {body}");
        let lines = view.read_with(cx, |view, _| view.explained("ask:try:feature/blocks@t").map(|held| held.lines.iter().map(|(_, text)| text.clone()).collect::<Vec<_>>()));
        assert_eq!(lines, Some(vec!["Which blocks are new?".to_string()]), "his question stands in the talk");
    }

    /// A question a started Job asks stands on the card flat, as the card's own question: titled by its words and named Question,
    /// its Job named once beside the time, with no second Needs you label and no card of its own inside. Its options answer under
    /// that Job.
    #[gpui::test]
    fn a_started_jobs_question_is_the_cards_own_with_no_card_or_needs_you_inside(cx: &mut TestAppContext) {
        const ASKS: &str = "On the Block documents page, what goes wrong when you click a comment thread in the margin?";
        const FROM: &str = "From Block schema and the first six blocks";
        let row = format!(
            r#"{{"id":"agent-margin","source":"agent","text":"{ASKS}","since":"2026-12-04T09:00:00Z","glyph":{{"kind":"question","said":"Question"}},"act":{{"kind":"answer","options":[{{"label":"It opens under the wrong block"}},{{"label":"Nothing opens"}}],"other":true}},"dismiss":"reason","from":{{"session_id":"mock-02","title":"Block schema and the first six blocks"}}}}"#
        );
        let (_view, posted, cx) = alone_over_fleet(cx, "fleet.session_waiting_unheld", "questions", &row, &[]);
        assert!(drawn(cx, Role::Article, &format!("Question: {ASKS}")), "the card is titled by the question and named Question");
        assert!(!drawn(cx, Role::Label, "Needs you"), "no second Needs you inside the card");
        assert!(!drawn(cx, Role::Article, ASKS), "no card of its own inside the card");
        let named = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.name.contains("Block schema and the first six blocks")).count());
        assert_eq!(named, 1, "the Job that asked is named once");
        assert!(drawn(cx, Role::Label, FROM), "in the card's head");
        for act in ["It opens under the wrong block", "Nothing opens", "Answer in words", "Remove"] {
            assert!(drawn(cx, Role::Button, act), "{act} is on the card");
        }
        pressed(cx, Role::Button, "Nothing opens");
        settle(cx);
        let posted = posted.lock().expect("the log").clone();
        let (_, body) = posted.iter().find(|(route, _)| route == "/sessions/waiting/answer").unwrap_or_else(|| panic!("the answer was not sent: {posted:?}"));
        assert!(body.contains(r#""session_id":"mock-02""#) && body.contains(r#""choice":1"#), "sent under the Job that asked, with its pick: {body}");
    }

    /// Two Jobs it started each raise a Ready to try: each is its own dot of the card, opening its own Job's build; the pane's Open
    /// list names each row by its Job, and a press on a row opens that Job's build. No "To review" list is drawn in the band.
    #[gpui::test]
    fn two_started_jobs_each_a_build_are_two_dots_and_two_named_rows_each_opening_its_own_build(cx: &mut TestAppContext) {
        let rows = r#"{"id":"try:mock-02","source":"ready_to_try","text":"Ready to try","since":"2026-12-04T09:00:00Z","glyph":{"kind":"waiting","said":"Ready to try"},"act":{"kind":"none"},"dismiss":"plain","from":{"session_id":"mock-02","title":"Block schema"}},{"id":"try:mock-03","source":"ready_to_try","text":"Ready to try","since":"2026-12-04T09:01:00Z","glyph":{"kind":"waiting","said":"Ready to try"},"act":{"kind":"none"},"dismiss":"plain","from":{"session_id":"mock-03","title":"Train board"}}"#;
        let one = r#"{"kind":"ready_to_try","id":"try:feature/blocks@t","at":"2026-12-04T09:00:00Z","offered_at":"2026-12-04T09:00:00Z","branch":"feature/blocks","tip":"t","about":"The first six blocks","in_build":true,"state":"open"}"#;
        let two = r#"{"kind":"ready_to_try","id":"try:feature/board@u","at":"2026-12-04T09:01:00Z","offered_at":"2026-12-04T09:01:00Z","branch":"feature/board","tip":"u","about":"The train board","in_build":true,"state":"open"}"#;
        let (view, _, cx) = alone_over_fleet(cx, "fleet.session_waiting_unheld", "to_review", rows, &[("mock-02", one), ("mock-03", two)]);
        let queue = view.read_with(cx, |view, cx| view.ask_queue("mock-01", cx).into_iter().map(|one| (one.item.kind, one.item.job, one.item.id)).collect::<Vec<_>>());
        assert_eq!(
            queue,
            vec![
                (super::super::review::Kind::Build, "mock-02".to_string(), "try:feature/blocks@t".to_string()),
                (super::super::review::Kind::Build, "mock-03".to_string(), "try:feature/board@u".to_string()),
            ],
            "each Job's build is its own dot"
        );
        assert!(!drawn(cx, Role::Region, "To review"), "no list is drawn in the band");
        assert!(drawn(cx, Role::Article, "Build to try: The first six blocks"), "the first dot is in front");
        // The second dot opens the second Job's build.
        let second = view.read_with(cx, |view, cx| view.ask_queue("mock-01", cx).len());
        assert_eq!(second, 2);
        view.update_in(cx, |view, window, cx| view.ask_to_front("try:feature/board@u", window, cx));
        redraw(cx);
        assert!(drawn(cx, Role::Article, "Build to try: The train board"), "the next dot is the other Job's build");
        // The pane's Open list names each row by its Job.
        let named: Vec<String> = view.read_with(cx, |view, cx| view.things("mock-01", cx).0.into_iter().filter_map(|thing| match thing {
            super::super::dock::Thing::Row(row) => Some(row.text.clone()),
            _ => None,
        }).collect());
        assert_eq!(named.len(), 2, "both rows stay in the pane: {named:?}");
        for (said, title, card) in [("Ready to try: Block schema", "Block schema", "The first six blocks"), ("Ready to try: Train board", "Train board", "The train board")] {
            let _ = title;
            // A press on the row opens that Job's build in the review sheet.
            view.update_in(cx, |view, window, cx| view.close_review(window, cx));
            redraw(cx);
            pressed(cx, Role::Button, &format!("Open {said}"));
            settle(cx);
            assert!(view.read_with(cx, |view, _| view.review_open()), "{said} opens the review sheet");
            let chosen = view.read_with(cx, |view, _| view.review_chosen().map(|item| (item.job, item.id)));
            assert_eq!(chosen.map(|(job, _)| job), Some(if card.contains("blocks") { "mock-02" } else { "mock-03" }.to_string()), "{said} opens its own Job's build");
        }
    }

    /// A Job below owes a walk each: the row is named by the walk's title and opens that Job's walk, the shown Job holding none of it.
    /// While the walk is still building, the row says Building and a press brings that Job forward.
    fn walk_rows() -> String {
        let row = |name: &str| {
            format!(
                r#"{{"id":"walk:armada://walk/{name}","source":"walk","text":"armada://walk/{name}","since":"2026-12-04T09:00:00Z","glyph":{{"kind":"walk","said":"Walk to open"}},"act":{{"kind":"walk","url":"armada://walk/{name}"}},"dismiss":"plain","from":{{"session_id":"mock-02","title":"Block schema and the first six blocks"}}}}"#
            )
        };
        format!("{},{}", row("native-blocks-draft"), row("native-blocks-document"))
    }

    fn window_row(name: &str, title: &str, state: &str) -> String {
        format!(r#"{{"kind":"row","row":{{"kind":"window","id":"win-{name}","at":"2026-12-04T09:00:00Z","title":"{title}","url":"armada://walk/{name}","build":{{"state":"{state}","commit":"3f9c2ab","at":"2026-12-04T09:01:00Z"}}}}}}"#)
    }

    #[gpui::test]
    fn a_started_jobs_walk_row_is_named_by_its_title_and_opens_that_jobs_walk(cx: &mut TestAppContext) {
        let (draft, document) = (window_row("native-blocks-draft", "Blocks draft", "ready"), window_row("native-blocks-document", "Blocks document", "ready"));
        let (view, posted, cx) = alone_over_fleet(cx, "fleet.session_waiting_unheld", "walks", &walk_rows(), &[("mock-02", &draft), ("mock-02", &document)]);
        settle(cx);
        redraw(cx);
        let queue = view.read_with(cx, |view, cx| view.ask_queue("mock-01", cx).into_iter().map(|one| one.item.name).collect::<Vec<_>>());
        assert_eq!(queue, ["Blocks draft", "Blocks document"], "the dots are named by the walks' titles, not their addresses");
        assert!(!drawn(cx, Role::Button, "Open armada://walk/native-blocks-draft"), "no row is titled with an address");
        for name in ["Open Blocks draft", "Open Blocks document"] {
            assert!(drawn(cx, Role::Button, name), "{name} is a row of the pane");
        }
        pressed(cx, Role::Button, "Open Blocks draft");
        settle(cx);
        assert_eq!(view.read_with(cx, |view, _| view.shown.as_ref().map(|job| job.to_string())).as_deref(), Some("mock-02"), "the press brings the Job that owes the walk forward");
        let posted = posted.lock().expect("the log").clone();
        let opened = posted.iter().find(|(route, _)| route == "/sessions/window/open").unwrap_or_else(|| panic!("the walk was not opened: {posted:?}"));
        assert!(opened.1.contains("mock-02") && opened.1.contains("native-blocks-draft"), "opened under the Job that owes it: {}", opened.1);
    }

    #[gpui::test]
    fn a_started_jobs_walk_still_building_says_building_and_a_press_brings_that_job_forward(cx: &mut TestAppContext) {
        let (draft, document) = (window_row("native-blocks-draft", "Blocks draft", "building"), window_row("native-blocks-document", "Blocks document", "building"));
        let (view, posted, cx) = alone_over_fleet(cx, "fleet.session_waiting_unheld", "walks", &walk_rows(), &[("mock-02", &draft), ("mock-02", &document)]);
        settle(cx);
        redraw(cx);
        assert!(drawn(cx, Role::Image, "Building"), "the row's mark says Building");
        pressed(cx, Role::Button, "Open Blocks draft, Building");
        settle(cx);
        assert_eq!(view.read_with(cx, |view, _| view.shown.as_ref().map(|job| job.to_string())).as_deref(), Some("mock-02"), "the press switches to that Job");
        assert!(posted.lock().expect("the log").iter().all(|(route, _)| route != "/sessions/window/open"), "a walk being built opens no window");
    }

    /// Every act on a row a Job below raised is that Job's: a press brings it forward and does the act there, whatever the act is.
    #[gpui::test]
    fn every_act_on_a_started_jobs_row_acts_under_that_job(cx: &mut TestAppContext) {
        let acts = [
            r#"{"kind":"reply"}"#,
            r#"{"kind":"message"}"#,
            r#"{"kind":"answer","options":[],"other":true}"#,
            r#"{"kind":"done","steps":["Open the Keychain"]}"#,
            r#"{"kind":"open_sketch","title":"Lone layout"}"#,
            r#"{"kind":"open_document","path":"docs/lone.md"}"#,
            r#"{"kind":"open_plan"}"#,
            r#"{"kind":"open_draft","row":"draft-1"}"#,
            r#"{"kind":"run","command":"true"}"#,
            r#"{"kind":"steps","steps":["Run it"],"command":"true"}"#,
            r#"{"kind":"steps","steps":["Read it"]}"#,
            r#"{"kind":"restart","label":"Refresh preview","build":"preview","adopt":false,"command":"restart-1"}"#,
            r##"{"kind":"approve_pr","target":"#12"}"##,
        ];
        for act in acts {
            let row = format!(
                r#"{{"id":"row:below","source":"agent","text":"Something Block schema owes","since":"2026-12-04T09:00:00Z","glyph":{{"kind":"waiting","said":"Waiting"}},"act":{act},"dismiss":"plain","from":{{"session_id":"mock-02","title":"Block schema and the first six blocks"}}}}"#
            );
            let (view, _, cx) = alone_over_fleet(cx, "fleet.some_other_refusal", "commands", &row, &[]);
            let (found, key) = view.read_with(cx, |view, cx| {
                let wire = view.needs_of("mock-01", cx).and_then(|needs| needs.sections.iter().flat_map(|section| &section.rows).find(|one| one.id == "row:below").cloned());
                (wire, "item:row:below".to_string())
            });
            let wire = found.unwrap_or_else(|| panic!("the row stands in the starter's Needs you for {act}"));
            view.update_in(cx, |view, window, cx| view.press_row(&key, &wire.id, &wire.act, window, cx));
            settle(cx);
            assert_eq!(view.read_with(cx, |view, _| view.shown.as_ref().map(|job| job.to_string())).as_deref(), Some("mock-02"), "{act} acts under the Job that raised the row");
            let marked = view.read_with(cx, |view, _| view.dock_of("mock-01").is_some_and(|dock| !dock.runs.is_empty()));
            assert!(!marked, "{act} ran nothing under the starter");
        }
    }

    /// Fleet's Needs you for Job `job`, holding `row`, read for the Job as its record stands now.
    fn hold_owner_view(view: &Entity<JobView>, cx: &mut VisualTestContext, job: &str, section: &str, row: &str) {
        let wire = format!(r#"{{"session_id":"{job}","sections":[{{"kind":"{section}","label":"{section}","rows":[{row}]}}],"fold":true,"review_in_band":true,"glyphs":[]}}"#);
        let held: ipc::NeedsYou = ipc::decode("NeedsYou", wire.as_bytes()).expect("the view decodes");
        let (fleet, key) = view.read_with(cx, |view, cx| {
            let record = view.record(job, cx).expect("the owner's record").clone();
            (view.fleet.clone().expect("a Fleet"), view.needs_read_key(job, &record, cx))
        });
        fleet.update(cx, |fleet, cx| {
            fleet.hold_needs(job, held, key);
            cx.notify();
        });
        settle(cx);
        redraw(cx);
    }

    fn below_row(act: &str) -> String {
        format!(
            r#"{{"id":"row:below","source":"agent","text":"Something Block schema owes","since":"2026-12-04T09:00:00Z","glyph":{{"kind":"waiting","said":"Waiting"}},"act":{act},"dismiss":"plain","from":{{"session_id":"mock-02","title":"Block schema and the first six blocks"}}}}"#
        )
    }

    /// A first press on a started Job's Done row, before that Job's Needs you is held, does nothing yet: the Job comes forward, its view
    /// is read, and the note box opens once Fleet holds the view.
    #[gpui::test]
    fn a_first_press_on_a_started_jobs_done_row_waits_for_that_jobs_needs_you_then_opens_its_note(cx: &mut TestAppContext) {
        let act = r#"{"kind":"done","steps":["Open the Keychain"]}"#;
        let (view, _, cx) = alone_over_fleet(cx, "fleet.some_other_refusal", "to_do", &below_row(act), &[]);
        let wire = view.read_with(cx, |view, cx| view.needs_of("mock-01", cx).and_then(|needs| needs.sections.iter().flat_map(|section| &section.rows).find(|one| one.id == "row:below").cloned())).expect("the row");
        view.update_in(cx, |view, window, cx| view.press_row("item:row:below", &wire.id, &wire.act, window, cx));
        settle(cx);
        assert_eq!(view.read_with(cx, |view, _| view.shown.as_ref().map(|job| job.to_string())).as_deref(), Some("mock-02"), "the press brings the Job forward");
        assert!(view.read_with(cx, |view, cx| view.needs_of("mock-02", cx).is_none()), "its Needs you is not held yet");
        let boxed = |view: &Entity<JobView>, cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.dock_of("mock-02").is_some_and(|dock| dock.row_box.is_some()));
        assert!(!boxed(&view, cx), "nothing is done against a view that is not there");
        let held = below_row(act).replace(r#","from":{"session_id":"mock-02","title":"Block schema and the first six blocks"}"#, "");
        hold_owner_view(&view, cx, "mock-02", "to_do", &held);
        assert!(boxed(&view, cx), "once Fleet holds the view the press goes through: the note box is open");
    }

    /// The same for the acts that look the row up in the owner's view, a sketch among them: they run once, after the view is held.
    #[gpui::test]
    fn an_act_on_a_started_jobs_sketch_row_runs_once_that_jobs_needs_you_is_held(cx: &mut TestAppContext) {
        let act = r#"{"kind":"open_sketch","title":"Lone layout"}"#;
        let (view, _, cx) = alone_over_fleet(cx, "fleet.some_other_refusal", "to_review", &below_row(act), &[]);
        let ran = std::rc::Rc::new(std::cell::RefCell::new(Vec::<bool>::new()));
        let probe = ran.clone();
        view.update_in(cx, |view, window, cx| {
            view.under_owner("mock-02", window, cx, move |this, _, cx| probe.borrow_mut().push(this.needs_of("mock-02", cx).is_some()));
        });
        settle(cx);
        assert!(ran.borrow().is_empty(), "it waits while the view is not held");
        let held = below_row(act).replace(r#","from":{"session_id":"mock-02","title":"Block schema and the first six blocks"}"#, "");
        hold_owner_view(&view, cx, "mock-02", "to_review", &held);
        assert_eq!(*ran.borrow(), [true], "it ran once, with the view held");
        hold_owner_view(&view, cx, "mock-02", "to_review", &held);
        assert_eq!(ran.borrow().len(), 1, "and no second time");
    }

    /// The same for a sketch to review that the Job's own thread holds no card for: it is a dot of the card, never a list's row.
    #[gpui::test]
    fn a_sketch_row_alone_is_the_card_and_never_a_list(cx: &mut TestAppContext) {
        let row = r#"{"id":"sketch:Lone layout","source":"sketch","text":"Lone layout","since":"2026-12-04T09:00:00Z","glyph":{"kind":"sketch","said":"Sketch to review"},"act":{"kind":"open_sketch","title":"Lone layout"},"dismiss":"plain"}"#;
        let (view, _, cx) = alone_over_fleet(cx, "fleet.some_other_refusal", "to_review", row, &[]);
        let queue = view.read_with(cx, |view, cx| view.ask_queue("mock-01", cx).into_iter().map(|one| one.item.id).collect::<Vec<_>>());
        assert_eq!(queue, vec!["sketch:Lone layout".to_string()], "the sketch is the card's one dot");
        assert!(!drawn(cx, Role::Region, "To review"), "no list is drawn");
        view.update_in(cx, |view, window, cx| view.fold_ask(true, window, cx));
        redraw(cx);
        pressed(cx, Role::Button, "Needs you");
        assert!(drawn(cx, Role::Article, "Needs you: Lone layout"), "the press on the band opens the card on it");
        assert!(!drawn(cx, Role::Region, "To review"), "and no list with it");
    }

    const OWN_ASK: &str = "Should Fleet make, lease and clean up worktrees for Voyages, Skiffs and crew?";
    const BELOW_ASK: &str = "Which Engine Room view opens first?";
    const ENGINE_SKETCH: &str = "sketch:Engine Room: one state, two views";

    /// A question with three picks waiting on a Job, naming `artifact` where given.
    fn question(id: &str, text: &str, artifact: Option<&str>) -> ipc::WaitingItem {
        let artifact = artifact.map_or(String::new(), |artifact| format!(r#","artifact":"{artifact}""#));
        let wire = format!(r#"{{"id":"{id}","text":"{text}","since":"2026-12-09T09:00:00Z","source":"agent","options":[{{"label":"Yes"}},{{"label":"No"}},{{"label":"Later"}}]{artifact}}}"#);
        ipc::decode("WaitingItem", wire.as_bytes()).expect("the item decodes")
    }

    /// The same question as a row of Fleet's Needs you, a started Job's where `from` names it.
    fn question_row(id: &str, text: &str, from: Option<&str>) -> String {
        let from = from.map_or(String::new(), |job| format!(r#","from":{{"session_id":"{job}","title":"Lead Engineer"}}"#));
        format!(
            r#"{{"id":"{id}","source":"agent","text":"{text}","since":"2026-12-09T09:00:00Z","glyph":{{"kind":"question","said":"Question"}},"act":{{"kind":"answer","options":[{{"label":"Yes"}},{{"label":"No"}},{{"label":"Later"}}],"other":false}},"dismiss":"plain"{from}}}"#
        )
    }

    /// The first Job on screen over a Fleet, its own list `own` and the second Job's `below`, its card drawn before any Needs you is held.
    fn asking_over_fleet<'a>(
        cx: &'a mut TestAppContext,
        own: Vec<ipc::WaitingItem>,
        below: Vec<ipc::WaitingItem>,
    ) -> (Entity<JobView>, Entity<crate::jobs::JobsList>, Entity<crate::fleet::FleetConnection>, &'a mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let mut jobs = crate::mock::jobs("needs-quiz").expect("the fixture decodes");
        let threads = crate::mock::threads("needs-quiz").expect("the threads decode");
        jobs.iter_mut().find(|one| one.id.as_str() == "mock-01").expect("the first Job").waiting_for = own;
        jobs.iter_mut().find(|one| one.id.as_str() == "mock-02").expect("the second Job").waiting_for = below;
        let fleet = cx.new(crate::fleet::FleetConnection::idle);
        let list = cx.new(|cx| crate::jobs::JobsList::mock_over(&jobs, fleet.clone(), cx));
        let (root, cx) = cx.add_window_view({
            let (list, threads) = (list.clone(), threads.clone());
            move |window, cx| super::super::parts_fold::Rooted::of(cx.new(|cx| JobView::new(list, Some(threads), window, cx)))
        });
        let view = root.read_with(cx, |root, _| root.view());
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
        list.update(cx, |list, cx| list.open("mock-01".to_string().into(), cx));
        redraw(cx);
        (view, list, fleet, cx)
    }

    /// The key a Needs you of the first Job is read for, as its list and the second Job's stand now.
    fn read_now(view: &Entity<JobView>, list: &Entity<crate::jobs::JobsList>, cx: &mut VisualTestContext) -> crate::fleet::NeedsKey {
        let own = view.read_with(cx, |view, cx| {
            let record = view.record("mock-01", cx).expect("the first Job's record").clone();
            view.needs_read_key("mock-01", &record, cx).own
        });
        let below = list.read_with(cx, |list, _| list.record("mock-02").expect("the second Job").waiting_for.clone());
        crate::fleet::NeedsKey { own, below: vec![("mock-02".to_string(), below)] }
    }

    /// The ids the card steps through for the first Job.
    fn queued(view: &Entity<JobView>, cx: &mut VisualTestContext) -> Vec<String> {
        view.read_with(cx, |view, cx| view.ask_queue("mock-01", cx).into_iter().map(|one| one.item.id).collect())
    }

    /// The Job's own question names a sketch, and its started Job's list moves after Fleet read the Needs you, so that read is
    /// behind for good where the next one fails. Every question the rail lists is a dot of the band all the same, and a press on
    /// the folded band opens the card on one.
    #[gpui::test]
    fn a_started_jobs_moved_list_never_hides_an_ask_the_rail_lists(cx: &mut TestAppContext) {
        let (view, list, fleet, cx) = asking_over_fleet(cx, vec![question("q-own", OWN_ASK, Some(ENGINE_SKETCH))], vec![question("q-below", BELOW_ASK, Some(ENGINE_SKETCH))]);
        let read_for = read_now(&view, &list, cx);
        let wire = format!(
            r#"{{"session_id":"mock-01","sections":[{{"kind":"questions","label":"Questions","rows":[{},{}]}}],"fold":true,"review_in_band":true,"glyphs":[]}}"#,
            question_row("q-own", OWN_ASK, None),
            question_row("q-below", BELOW_ASK, Some("mock-02"))
        );
        let held: ipc::NeedsYou = ipc::decode("NeedsYou", wire.as_bytes()).expect("the view decodes");
        // The started Job asks one more thing after the read; Fleet's next read of the view fails.
        let mut records = list.read_with(cx, |list, _| list.records().to_vec());
        records.iter_mut().find(|one| one.id.as_str() == "mock-02").expect("the second Job").waiting_for.push(question("q-later", "Keep the old dock?", None));
        let (port, _) = recording_fleet("fleet.some_other_refusal");
        fleet.update(cx, |fleet, _| fleet.hold_needs("mock-01", held, read_for));
        list.update(cx, |list, cx| list.replace_records(records, cx));
        fleet.update(cx, |fleet, cx| fleet.connect_at(port, cx));
        settle(cx);
        redraw(cx);
        let queue = queued(&view, cx);
        assert!(queue.iter().any(|id| id == "q-own"), "the Job's own question is a dot: {queue:?}");
        assert!(queue.iter().any(|id| id == "q-below"), "so is the started Job's: {queue:?}");
        view.update_in(cx, |view, window, cx| view.fold_ask(true, window, cx));
        redraw(cx);
        pressed(cx, Role::Button, "Needs you");
        let cards = super::super::parts_fold::drawn_like(cx, Role::Article, "");
        assert!(cards.iter().any(|name| name.ends_with(OWN_ASK) || name.ends_with(BELOW_ASK)), "the press opens the card on a question: {cards:?}");
    }

    /// While Fleet reads the Needs you again, the card holds still: the ask in front stays in front, and one the Job asks meanwhile
    /// stands behind it, never hidden until the read lands.
    #[gpui::test]
    fn an_ask_coming_while_the_needs_you_is_read_stands_behind_the_one_in_front(cx: &mut TestAppContext) {
        let (view, list, fleet, cx) = asking_over_fleet(cx, vec![question("q-own", OWN_ASK, None)], Vec::new());
        // No row of the view is a started Job's, so it is read for the Job's own list alone.
        let read_for = crate::fleet::NeedsKey { below: Vec::new(), ..read_now(&view, &list, cx) };
        let wire = format!(r#"{{"session_id":"mock-01","sections":[{{"kind":"questions","label":"Questions","rows":[{}]}}],"fold":true,"review_in_band":true,"glyphs":[]}}"#, question_row("q-own", OWN_ASK, None));
        let held: ipc::NeedsYou = ipc::decode("NeedsYou", wire.as_bytes()).expect("the view decodes");
        let (port, _) = recording_fleet("fleet.some_other_refusal");
        let thread = crate::mock::threads("needs-quiz").expect("the threads decode").get("mock-01").expect("the first Job's thread").clone();
        fleet.update(cx, |fleet, cx| {
            fleet.hold_needs("mock-01", held, read_for);
            fleet.hold_threads([thread]);
            fleet.connect_at(port, cx);
        });
        settle(cx);
        redraw(cx);
        assert_eq!(queued(&view, cx), vec!["q-own".to_string()], "the one question is the card's");
        // The Job asks a second question: its list moves, and the read for it is under way, not landed.
        let mut records = list.read_with(cx, |list, _| list.records().to_vec());
        records.iter_mut().find(|one| one.id.as_str() == "mock-01").expect("the first Job").waiting_for.push(question("q-next", BELOW_ASK, None));
        list.update(cx, |list, cx| list.replace_records(records, cx));
        let key = crate::fleet::NeedsKey { below: Vec::new(), ..read_now(&view, &list, cx) };
        assert!(fleet.read_with(cx, |fleet, _| fleet.needs_coming("mock-01", &key)), "the read for the new list is under way");
        assert_eq!(queued(&view, cx), vec!["q-own".to_string(), "q-next".to_string()], "the one in front stays, the new one stands behind it");
    }

    /// A row that asks him to do something with steps, as the card draws it: the words, the steps, the command and its keys.
    const STEPS: &str = "Save your Shortcut API token in the Keychain so eDSCR's Issues can read Shortcut";

    fn steps_row(command: Option<&str>) -> String {
        let command = command.map_or(String::new(), |command| format!(r#","command":"{command}""#));
        format!(
            r#"{{"id":"steps-1","source":"agent","text":"{STEPS}","since":"2026-12-04T09:00:00Z","glyph":{{"kind":"steps","said":"Steps"}},"act":{{"kind":"steps","steps":["Open Keychain Access","Add a password named `shortcut-token`"]{command}}},"dismiss":"plain"}}"#
        )
    }

    /// A row with steps and a command is drawn whole on the card: its words, its steps, its command, Run, Copy, Done and ×, and Run
    /// runs the command where the Job works.
    #[gpui::test]
    fn a_steps_row_with_a_command_is_drawn_whole_in_the_card_and_its_run_key_runs_it(cx: &mut TestAppContext) {
        let (view, _, cx) = alone_over_fleet(cx, "fleet.some_other_refusal", "commands", &steps_row(Some("true")), &[]);
        assert!(drawn(cx, Role::Article, &format!("Needs you: {STEPS}")), "the row is the card's one ask");
        assert!(drawn(cx, Role::List, "Steps") && drawn(cx, Role::Group, "Command"), "its steps and its command are drawn");
        for key in ["Run".to_string(), "Copy".to_string(), "Done".to_string(), format!("Remove {STEPS}")] {
            assert!(drawn(cx, Role::Button, &key), "{key} is on the card");
        }
        pressed(cx, Role::Button, "Run");
        let mark = view.read_with(cx, |view, _| view.dock_of("mock-01").and_then(|dock| dock.runs.get("true").cloned()));
        assert!(mark.is_some(), "the press ran the command, and its mark stands");
    }

    /// A row with steps and no command shows its steps, and a press on the card never folds it away.
    #[gpui::test]
    fn a_steps_row_without_a_command_shows_its_steps_and_a_press_folds_nothing(cx: &mut TestAppContext) {
        let (view, _, cx) = alone_over_fleet(cx, "fleet.some_other_refusal", "commands", &steps_row(None), &[]);
        assert!(drawn(cx, Role::List, "Steps"), "the steps are drawn");
        assert!(!drawn(cx, Role::Group, "Command") && !drawn(cx, Role::Button, "Run"), "no command, so no Run");
        assert!(drawn(cx, Role::Button, "Done") && drawn(cx, Role::Button, &format!("Remove {STEPS}")), "Done and × are the card's usual");
        pressed(cx, Role::List, "Steps");
        assert!(!view.read_with(cx, |view, _| view.ask_folded("mock-01")), "a press on the words folds nothing");
        assert!(drawn(cx, Role::List, "Steps"), "the steps stay");
    }

    /// Any other refusal keeps showing its words, and the row comes back for his next try.
    #[gpui::test]
    fn another_refusal_of_a_row_still_says_its_words(cx: &mut TestAppContext) {
        let (_, hidden, said) = started_row_acted(cx, "fleet.some_other_refusal", answered_by_button);
        assert!(!hidden && said, "put back with Fleet's words");
        let (_, hidden, said) = started_row_acted(cx, "fleet.some_other_refusal", answered_by_deck);
        assert!(!hidden && said, "the deck says Fleet's words");
    }

    /// A round of a quiz is in front: the second Job's, on the mock scenario that waits it there.
    #[gpui::test]
    fn the_round_end_keeps_every_pick(cx: &mut TestAppContext) {
        let (view, cx) = open_round(cx);

        let key = "quiz:first-mate-2";
        let (id, card, total) = view.read_with(cx, |view, cx| {
            let id = view.shown.clone().expect("a Job is open");
            let (card, questions) = view.quiz_card(&id, key, cx).expect("the round is waiting on the Job");
            (id, card, questions.len())
        });
        assert_eq!(total, 3);

        // Two boxes on the several-pick question, then one answer on each of the others, then the round's end.
        view.update_in(cx, |view, window, cx| {
            view.deck_pick(key, 0, total, 0, true, window, cx);
            view.deck_pick(key, 0, total, 1, true, window, cx);
            view.deck_pick(key, 1, total, 1, false, window, cx);
            view.deck_pick(key, 2, total, 0, false, window, cx);
            view.deck_primary(&id, key, &Source::Quiz(Rc::new(card)), Vec::new(), total, 2, window, cx);
        });
        let ending = view.read_with(cx, |view, _| view.dock_of(&id).and_then(|dock| dock.decks.get(key)).expect("the deck is kept").ending);
        assert!(ending, "the round's end is in front");

        view.update_in(cx, |view, window, cx| view.deck_end_pick(key, 1, window, cx));

        let deck = view.read_with(cx, |view, _| view.dock_of(&id).and_then(|dock| dock.decks.get(key)).expect("the deck is kept").clone());
        assert_eq!(deck.end_pick, Some(1), "the end is chosen");
        assert_eq!(deck.picked, vec![vec![0, 1], vec![1], vec![0]], "every question keeps its picks through the round's end");
    }

    /// Where the last frame drew the element with this role and name: the place a click on it lands.
    fn drawn_at(cx: &mut VisualTestContext, role: Role, name: &str) -> gpui::Point<gpui::Pixels> {
        cx.update(|window, cx| {
            let book = cx.global::<crate::labels::LabelBook>();
            book.drawn(window.window_handle().window_id()).iter().rev().find(|one| one.role == role && one.name == name).map(|one| one.shown.center())
        })
        .unwrap_or_else(|| panic!("{name} is not drawn"))
    }

    /// The round's end, driven as he does: Wrap up is clicked where it is drawn, Go on turns on, and its click sends the round.
    #[gpui::test]
    fn the_round_end_sends_the_round_with_its_picks(cx: &mut TestAppContext) {
        let (view, cx) = open_round(cx);
        let key = "quiz:first-mate-2";
        let (id, card, total) = view.read_with(cx, |view, cx| {
            let id = view.shown.clone().expect("a Job is open");
            let (card, questions) = view.quiz_card(&id, key, cx).expect("the round is waiting on the Job");
            (id, card, questions.len())
        });
        let deck_of = |view: &Entity<JobView>, cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.dock_of(&id).and_then(|dock| dock.decks.get(key)).expect("the deck is kept").clone());
        // Go on is on while the card the keys hold has a yes: the same `ready` the button is drawn from.
        let go_on = |view: &Entity<JobView>, cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.pages.get(&id).and_then(|page| page.keys.get(&format!("question:{key}"))).is_some_and(|card| card.yes.is_some()));

        view.update_in(cx, |view, window, cx| {
            view.deck_pick(key, 0, total, 0, true, window, cx);
            view.deck_pick(key, 0, total, 1, true, window, cx);
            view.deck_pick(key, 1, total, 1, false, window, cx);
            view.deck_pick(key, 2, total, 0, false, window, cx);
            view.deck_primary(&id, key, &Source::Quiz(Rc::new(card)), Vec::new(), total, 2, window, cx);
        });
        redraw(cx);
        assert!(deck_of(&view, cx).ending, "Send round opened the round's end");
        assert!(!go_on(&view, cx), "with no end chosen, Go on waits");

        let wrap_up = drawn_at(cx, Role::RadioButton, "Wrap up");
        cx.simulate_click(wrap_up, gpui::Modifiers::none());
        redraw(cx);
        let deck = deck_of(&view, cx);
        assert_eq!(deck.end_pick, Some(1), "a click on Wrap up picks it");
        assert_eq!(deck.picked, vec![vec![0, 1], vec![1], vec![0]], "and every question still holds its picks");
        assert!(go_on(&view, cx), "and Go on turns on");

        let go = drawn_at(cx, Role::Button, "Go on");
        cx.simulate_click(go, gpui::Modifiers::none());
        redraw(cx);
        assert!(deck_of(&view, cx).sending, "a click on Go on sends the round");
    }

    /// A ⌘-click, or ⌘ with a number, adds an option to a one-pick question's picks and flips it off again, and two picks draw as boxes.
    #[gpui::test]
    fn command_picks_toggle_options_on_any_question(cx: &mut TestAppContext) {
        let (view, cx) = open_round(cx);
        let key = "quiz:first-mate-2";
        let total = view.read_with(cx, |view, cx| {
            let id = view.shown.clone().expect("a Job is open");
            view.quiz_card(&id, key, cx).expect("the round is waiting on the Job").1.len()
        });
        let id = view.read_with(cx, |view, _| view.shown.clone().expect("a Job is open"));
        let picked = |view: &Entity<JobView>, cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.dock_of(&id).and_then(|dock| dock.decks.get(key)).expect("the deck is kept").picked[1].clone());

        // A plain pick on the one-pick question, then ⌘ adds the other option and a second ⌘ press takes it off.
        view.update_in(cx, |view, window, cx| view.deck_pick(key, 1, total, 0, false, window, cx));
        view.update_in(cx, |view, window, cx| view.deck_toggle(key, 1, total, 1, window, cx));
        assert_eq!(picked(&view, cx), vec![0, 1], "⌘ adds a second pick");
        redraw(cx);
        assert_eq!(drawn_at(cx, Role::CheckBox, "Until it ends").x, drawn_at(cx, Role::CheckBox, "Until it ends").x, "two picks draw as boxes");
        view.update_in(cx, |view, window, cx| view.deck_toggle(key, 1, total, 1, window, cx));
        assert_eq!(picked(&view, cx), vec![0], "a second ⌘ press takes it off");
    }

    /// A round is one ask of the Needs you card, in Fleet's place, and never a row of the panel, so the two never draw a quiz
    /// side by side.
    #[gpui::test]
    fn a_round_is_an_ask_of_the_card_and_no_row_of_the_panel(cx: &mut TestAppContext) {
        let (view, cx) = open_round(cx);
        let (queued, rows) = view.read_with(cx, |view, cx| {
            let queued: Vec<(super::super::review::Kind, String)> = view.ask_queue("mock-02", cx).into_iter().map(|one| (one.item.kind, one.item.id)).collect();
            let (things, _) = view.things("mock-02", cx);
            (queued, things.iter().map(super::super::JobView::thing_key).collect::<Vec<_>>())
        });
        assert_eq!(queued, vec![(super::super::review::Kind::Quiz, "quiz:first-mate-2".to_string())], "the round is the card's ask");
        assert!(!rows.iter().any(|key| key.contains("quiz:")), "and no row of the panel: {rows:?}");
    }

    /// Two rounds open on one Job are two asks of the card. Paged to the second, a number picks on the second round's question
    /// in front and leaves the first round as it was. Before the rounds were asks, a press on a round's row folded the panel
    /// so neither opened, and a number answered the first round whichever was in front.
    #[gpui::test]
    fn two_rounds_are_two_asks_and_a_number_picks_on_the_one_in_front(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let (first, second) = ("quiz:first-mate-2", "quiz:first-mate-3");
        let mut jobs = crate::mock::jobs("needs-quiz").expect("the fixture decodes");
        let job = jobs.iter_mut().find(|job| job.id.as_str() == "mock-02").expect("the Job the round waits on");
        let mut round = job.waiting_for.iter().find(|one| one.id == first).expect("the first round waits").clone();
        round.id = second.to_string();
        round.text = "Quiz: First mate, round 3".to_string();
        job.waiting_for.push(round);
        let threads = crate::mock::threads("needs-quiz").expect("the threads decode");
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&jobs, cx));
        let (view, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
        list.update(cx, |list, cx| list.open("mock-02".to_string().into(), cx));
        redraw(cx);

        let queued = view.read_with(cx, |view, cx| view.ask_queue("mock-02", cx).into_iter().map(|one| (one.item.kind, one.item.id)).collect::<Vec<_>>());
        let quiz = super::super::review::Kind::Quiz;
        assert_eq!(queued, vec![(quiz, first.to_string()), (quiz, second.to_string())], "each round is an ask of its own");

        let next = drawn_at(cx, Role::Button, "Next ask");
        cx.simulate_click(next, gpui::Modifiers::none());
        redraw(cx);
        let front = view.read_with(cx, |view, cx| {
            let queue = view.ask_queue("mock-02", cx);
            queue[view.front_at("mock-02", &queue)].item.id.clone()
        });
        assert_eq!(front, second, "› brings the second round to the front");

        view.update_in(cx, |view, window, cx| window.focus(&view.dock_focus, cx));
        cx.simulate_keystrokes("1");
        redraw(cx);
        let (picked_second, picked_first) = view.read_with(cx, |view, _| {
            let decks = view.dock_of("mock-02").map(|dock| dock.decks.clone()).unwrap_or_default();
            (decks.get(second).map(|deck| deck.picked.clone()), decks.get(first).map(|deck| deck.picked.clone()))
        });
        assert_eq!(picked_second.as_ref().and_then(|picked| picked.first()), Some(&vec![0]), "1 picks the first option of the second round's question in front");
        assert!(picked_first.is_none_or(|picked| picked.iter().all(Vec::is_empty)), "and the first round is untouched");
    }

    /// A quiz round can be put away whole: its card draws Dismiss beside Skip question.
    #[gpui::test]
    fn a_quiz_round_draws_dismiss(cx: &mut TestAppContext) {
        let (_view, cx) = open_round(cx);
        drawn_at(cx, Role::Button, "Dismiss");
    }
}
