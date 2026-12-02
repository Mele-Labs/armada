//! The one place a Job asks: the Needs you card over the message box (his ruling of 1 Dec 2026, reversing the thread's quick
//! cards of 25 Nov). Of every ask the Job has open, then those of the Jobs it started, each marked with that Job's title, the
//! ask in front stands whole: its kind, the question, why it is first and its answers. Next and Then name the two after it, and
//! the dots in the band stand for each. Answered, the next steps up. The thread draws an ask as a quiet line where it was
//! raised, and a press on the line brings it to the front here.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, KeyDownEvent, Pixels, Role, SharedString, Window};
use ipc::{AnswerWaiting, SessionId, SessionRow, ThreadItem};

use super::acts::SHEET;
use super::first_card::glyph_button;
use super::reader_sheet::artifact_in;
use super::review::{Ask, Item, Kind};
use super::rows::{glyph, tip, Size};
use super::sketch_card::Kind as Press;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::card::press::{chip, pressed};
use crate::ways;

/// One ask in the card's queue, and the started Job it came from, by id and title. None for the Job's own.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Queued {
    pub item: Item,
    pub from: Option<(String, String)>,
}

impl Queued {
    /// The Job the ask waits in: the started Job's, else the shown Job's.
    fn job(&self) -> &str {
        self.from.as_ref().map_or(self.item.job.as_str(), |(job, _)| job.as_str())
    }
}

impl JobView {
    /// The asks the card steps through, in Fleet's order: the Job's own, and each started Job's at the place Fleet gives it, ahead
    /// of the Job's own ask at that place. Until Fleet sends a needs row's `from`, the started Jobs are the mock's
    /// (`mock::asks_from_started`).
    pub(super) fn ask_queue(&self, job: &str, cx: &gpui::App) -> Vec<Queued> {
        let mut queue: Vec<(u32, Queued)> = self.job_asks(job, None, cx).into_iter().map(|item| (self.fleet_place(job, &item, cx).0, Queued { item, from: None })).collect();
        let hidden = self.dock_of(job).map(|dock| &dock.hidden);
        for (started, place) in crate::mock::asks_from_started(job) {
            let title = self.record(started, cx).and_then(|record| record.title.clone()).unwrap_or_else(|| "New Job".into());
            let asks = self.job_asks(started, None, cx).into_iter().filter(|item| !hidden.is_some_and(|hidden| hidden.contains(&item.id)));
            queue.extend(asks.map(|item| (*place, Queued { item, from: Some((started.to_string(), title.clone())) })));
        }
        // An ask with no place stands last.
        queue.sort_by_key(|(place, one)| (if *place == 0 { u32::MAX } else { *place }, one.from.is_none()));
        queue.into_iter().map(|(_, one)| one).collect()
    }

    /// Where the ask in front stands in the queue: the one brought to the front while it still waits, else the first.
    fn front_at(&self, job: &str, queue: &[Queued]) -> usize {
        let chosen = self.dock_of(job).and_then(|dock| dock.ask_front.as_deref());
        queue.iter().position(|one| Some(one.item.id.as_str()) == chosen).unwrap_or(0)
    }

    /// The ask `item` comes to the front of the card, unfolded, with the keys on it. Where the card does not hold it, the sheet
    /// opens on it.
    pub(super) fn ask_to_front(&mut self, item: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let held = self.ask_queue(&job, cx).into_iter().find(|one| super::ask_line::same_item(&one.item.id, item) || (item.starts_with("plan:") && one.item.kind == Kind::Plan && one.from.is_none()));
        let Some(held) = held else {
            self.open_ask(item, window, cx);
            return;
        };
        if let Some(dock) = self.dock_mut() {
            dock.ask_front = Some(held.item.id);
            dock.ask_folded = false;
        }
        window.focus(&self.dock_focus, cx);
        cx.notify();
    }

    /// Esc on the card folds it to its band; a press on the band opens it again.
    pub(super) fn fold_ask(&mut self, folded: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dock) = self.dock_mut() {
            dock.ask_folded = folded;
        }
        if folded {
            self.composer.input.update(cx, |input, cx| input.focus(window, cx));
        } else {
            window.focus(&self.dock_focus, cx);
        }
        cx.notify();
    }

    /// The name of the ask in front, which the folded band shows.
    pub(super) fn front_ask_name(&self, job: &str, cx: &gpui::App) -> Option<SharedString> {
        let mut queue = self.ask_queue(job, cx);
        let at = self.front_at(job, &queue);
        (at < queue.len()).then(|| SharedString::from(queue.swap_remove(at).item.name))
    }

    /// Whether the card stands folded to its band.
    pub(super) fn ask_folded(&self, job: &str) -> bool {
        self.dock_of(job).is_some_and(|dock| dock.ask_folded)
    }

    /// The dots in the band: one for each ask in the queue, the one in front filled. A press brings that ask to the front.
    pub(super) fn ask_dots(&self, job: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let queue = self.ask_queue(job, cx);
        if queue.len() < 2 {
            return None;
        }
        let front = self.front_at(job, &queue);
        let ink = look.color(token::FG_INVERSE);
        let dots = queue.iter().enumerate().map(|(at, one)| {
            let on = at == front;
            let said = match &one.from {
                Some((_, title)) => format!("{}, from {title}", one.item.name),
                None => one.item.name.clone(),
            };
            let item = one.item.id.clone();
            let dot = div()
                .id(SharedString::from(format!("ask-dot:{at}")))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::SPACE_4))
                .rounded_full()
                .cursor_pointer()
                .tab_index(0)
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .focus_visible(|style| style.border_color(look.color(token::FG_INVERSE)))
                .tooltip(tip(said.clone()))
                .child(div().size(look.length(token::SPACE_2)).rounded_full().when(on, |dot| dot.bg(ink)).when(!on, |dot| dot.border(look.length(token::BORDER_WIDTH)).border_color(ink.opacity(0.7))));
            let dot = pressed(dot, cx, move |this, window, cx| this.ask_to_front(&item, window, cx));
            labelled(dot, Role::Button, if on { format!("Now: {said}") } else { said }).into_any_element()
        });
        Some(labelled(div().id("ask-dots").flex_none().flex().items_center().children(dots), Role::List, "Asks").into_any_element())
    }

    /// The card under the band: the ask in front whole, then Next and Then. None where nothing asks, or folded.
    pub(super) fn render_one_ask(&self, id: &SharedString, room: Pixels, cx: &Context<Self>) -> Option<AnyElement> {
        let queue = self.ask_queue(id, cx);
        if queue.is_empty() || self.ask_folded(id) {
            return None;
        }
        let look = cx.look();
        let at = self.front_at(id, &queue);
        let now = &queue[at];
        let ask = self.ask_of(&now.item);
        let (icon, word, hue) = ask.mark();
        let hue = look.color(hue);
        let kind = labelled(
            div().id("ask-kind").flex_none().tooltip(tip(ask.wants())).child(chip(word, hue, hue.opacity(0.16), look).child(glyph(look, icon, Size::Small, hue))),
            Role::Label,
            word,
        );
        let from = now.from.as_ref().map(|(_, title)| {
            labelled(
                // A long title gives way before the age and Open in sheet do.
                div()
                    .id("ask-from")
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_BADGE))
                    .px(look.length(token::SPACE_2))
                    .rounded_full()
                    .bg(look.color(token::BG_HOVER))
                    .text_color(look.color(token::FG_DEFAULT))
                    .text_size(look.length(token::TEXT_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .tooltip(tip(format!("Asked by {title}, a Job this Job started")))
                    .child(div().min_w_0().truncate().child(SharedString::from(title.clone())))
                    .child(div().flex_none().child(glyph(look, "corner-down-right", Size::Small, look.color(token::FG_MUTED)))),
                Role::Label,
                format!("From {title}"),
            )
        });
        let age = super::rows::age(&now.item.since, chrono::Local::now()).map(|age| div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(age));
        let opens = now.item.id.clone();
        let started = now.from.is_some();
        let sheet = labelled(
            pressed(glyph_button(look, "ask-sheet".into(), "Open in sheet", "layout-grid", Press::Ghost, true).tooltip(tip("Read it whole in the review sheet")), cx, move |this, window, cx| {
                if started {
                    this.review_all(window, cx);
                } else {
                    this.open_ask(&opens, window, cx);
                }
            }),
            Role::Button,
            "Open in sheet",
        );
        let head = div().flex().items_center().gap(look.length(token::SPACE_2)).child(kind).children(from).child(div().flex_1()).children(age).child(sheet);
        let (_, why) = self.fleet_place(now.job(), &now.item, cx);
        let why = why.trim().to_string();
        let question = labelled(
            div()
                .id("ask-question")
                .text_size(look.length(token::TEXT_LG))
                .line_height(look.length(token::LEADING_LG))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(SharedString::from(now.item.name.clone())),
            Role::Heading,
            now.item.name.clone(),
        );
        let why = (!why.is_empty()).then(|| {
            labelled(
                div().id("ask-why").text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(why.clone())),
                Role::Label,
                why,
            )
        });
        let body = self.ask_body(id, now, look, cx);
        let after: Vec<AnyElement> = queue.iter().enumerate().filter(|(place, _)| *place != at).take(2).enumerate().map(|(n, (_, one))| self.after_line(if n == 0 { "Next" } else { "Then" }, one, look, cx)).collect();
        let after = (!after.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .pt(look.length(token::SPACE_3))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .children(after)
        });
        let card = div()
            .id("one-ask")
            .when(!self.needs_up(id, cx), |card| card.track_focus(&self.dock_focus))
            .on_key_down(cx.listener(Self::on_ask_key))
            .flex_none()
            .max_h(room * 0.55)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .pt(look.length(token::SPACE_3))
            .pb(look.length(token::SPACE_4))
            .bg(look.color(token::BG_RAISED))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(head)
            .child(div().flex().flex_col().gap(look.length(token::SPACE_1)).child(question).children(why))
            .children(body)
            .children(after);
        Some(labelled(card, Role::Article, format!("{word}: {}", now.item.name)).into_any_element())
    }

    /// The ask's own answers, as its kind has them: a question's options, the takes, a plan's track and Approve, a draft's
    /// words and Approve, the builds to try.
    /// A kind still to join, such as the quiz's round, should draw its body here through `deck` with its own `Source`.
    fn ask_body(&self, id: &SharedString, now: &Queued, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let item = &now.item;
        let page = self.pages.get(id)?;
        match item.kind {
            Kind::Question => Some(self.option_buttons(now, look, cx)),
            Kind::Artifact if now.from.is_none() => self.parts_inside(SHEET, artifact_in(item)?, Some(&item.name), page, look, cx),
            Kind::Build if now.from.is_none() => self.build_answers(item, look, cx),
            Kind::Plan if now.from.is_none() => {
                let record = self.record(id, cx)?;
                let card = self.thread(id, cx).and_then(|held| held.head.plan.clone());
                let plan = record.plan.as_ref();
                let track = plan.and_then(super::plan_small::Mini::of).map(|mini| super::plan_small::mini_track(look, "ask-plan", &mini, None));
                let summary = plan.and_then(|plan| plan.summary.lines().next().map(str::to_string)).filter(|line| !line.trim().is_empty());
                let own = card.filter(|card| plan.is_some_and(|plan| plan.version == card.version)).map(|card| (SHEET, card.id.clone(), card.version));
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_3))
                        .children(summary.map(|line| div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(line))))
                        .children(track)
                        .child(self.first_answers(item, own, cx))
                        .into_any_element(),
                )
            }
            Kind::Draft if now.from.is_none() => {
                let words = self.thread(id, cx).and_then(|held| {
                    held.items.iter().find_map(|one| match one {
                        ThreadItem::Row { row: SessionRow::Draft { id: draft, text, .. } } if format!("draft:{draft}") == item.id => Some(text.replace("**", "")),
                        _ => None,
                    })
                });
                let words = words.map(|words| {
                    div()
                        .max_h(look.length(token::SPACE_12) * 2.)
                        .overflow_hidden()
                        .px(look.length(token::SPACE_3))
                        .py(look.length(token::SPACE_2))
                        .rounded(look.length(token::RADIUS_MD))
                        .bg(look.color(token::BG_SUNKEN))
                        .text_size(look.length(token::TEXT_SM))
                        .line_height(look.length(token::LEADING_SM))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(SharedString::from(words))
                });
                Some(div().flex().flex_col().gap(look.length(token::SPACE_3)).children(words).child(self.first_answers(item, None, cx)).into_any_element())
            }
            _ if now.from.is_none() => Some(self.first_answers(item, None, cx)),
            _ => None,
        }
    }

    /// A build to try: what it is, where it stands against the preview, then the Refresh keys while the preview does not hold it,
    /// and Show me how, Skip and Remind me, which wait until it does, as the card's foot does.
    fn build_answers(&self, item: &Item, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        use super::ready_card::{Parts, RefreshKeys};
        let card = self.build_card(item, cx)?;
        let preview = self.preview_of(&card, cx);
        let tried = card.in_build;
        let about = div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(card.about.clone()));
        let state = preview.word().map(|word| {
            labelled(
                div()
                    .id("ask-build-state")
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::STATUS_AWAITING_REVIEW))
                    .tooltip(tip(preview.tip()))
                    .child(glyph(look, "circle-dashed", Size::Small, look.color(token::STATUS_AWAITING_REVIEW)))
                    .child(word),
                Role::Status,
                word,
            )
        });
        let refresh = (!tried).then(|| self.refresh_preview_keys(&format!("ask:{}", card.id), &RefreshKeys { ready: preview.refreshes(), why: preview.tip() }, look, cx));
        let wait = "Waits until your preview holds this build";
        let shows = Parts::of(&card).first_go().is_some();
        let run = |act: super::band_card::Act| {
            let held = card.clone();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                let run = this.ready_run(SHEET, &held, Parts::of(&held));
                run(this, act, window, cx);
            }
        };
        let answer = |id: &'static str, said: &'static str, icon: &'static str, hint: &'static str, on: bool| {
            let button = glyph_button(look, id.into(), said, icon, Press::Secondary, true).tooltip(tip(if on { hint } else { wait }));
            if on { button } else { button.opacity(0.5).cursor_default() }
        };
        let how = answer("ask-build-how", "Show me how", "play", "Go through the steps", tried && shows);
        let how = if tried && shows { pressed(how, cx, run(super::band_card::Act::Open)) } else { how };
        let skip = answer("ask-build-skip", "Skip", "skip-forward", "Land it without trying it in your preview", tried);
        let skip = if tried { pressed(skip, cx, run(super::band_card::Act::Skip)) } else { skip };
        let remind = answer("ask-build-remind", "Remind me", "clock", "Bring this build back later", tried);
        let held = card.clone();
        let remind = if tried { pressed(remind, cx, move |this, window, cx| this.open_remind(SHEET, &held, window, cx)) } else { remind };
        // Its menu opens under the button, so the button's edges are kept as the card's are.
        let drawn = self.shown.as_ref().and_then(|job| self.pages.get(job)).map(|page| page.keys.spot(&format!("remind:{}", card.id), cx).bounds);
        let remind = div().relative().flex_none().child(labelled(remind, Role::Button, "Remind me")).children(drawn.map(|drawn| gpui::canvas(move |bounds, _, _| drawn.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full()));
        let answers = div()
            .id("ask-build-answers")
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .children(refresh)
            .child(labelled(how, Role::Button, "Show me how"))
            .child(labelled(skip, Role::Button, "Skip"))
            .child(remind);
        Some(div().flex().flex_col().gap(look.length(token::SPACE_2)).child(about).children(state).child(labelled(answers, Role::Toolbar, "Answers")).into_any_element())
    }

    /// A question's options as buttons, each with its number, the Job's pick marked; then Answer in words.
    fn option_buttons(&self, now: &Queued, look: &Look, cx: &Context<Self>) -> AnyElement {
        let options = self.record(now.job(), cx).and_then(|record| record.waiting_for.iter().find(|one| one.id == now.item.id).map(|one| one.options.clone())).unwrap_or_default();
        let pick = ways::pick_of(&options);
        let buttons = options.iter().enumerate().map(|(at, option)| {
            let name = ways::name_of(&option.label).to_string();
            let picked = pick == Some(at);
            let held = now.clone();
            let number = div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::LEADING_SM))
                .rounded(look.length(token::RADIUS_SM))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::FG_MUTED))
                .child(SharedString::from((at + 1).to_string()));
            let button = div()
                .id(SharedString::from(format!("ask-option:{at}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_CONTROL))
                .pl(look.length(token::SPACE_1))
                .pr(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(if picked { token::ACCENT } else { token::BORDER_STRONG }))
                .bg(look.color(token::BG_OVERLAY))
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .cursor_pointer()
                .tab_index(0)
                .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                .text_size(look.length(token::TEXT_SM))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(number)
                .child(SharedString::from(name.clone()))
                .when(picked, |button| button.child(div().text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_BODY))).text_color(look.color(token::FG_MUTED)).child("Job's pick")))
                .when_some(ways::button_tip(&options, at), |button, said| button.tooltip(tip(said)));
            labelled(pressed(button, cx, move |this, window, cx| this.answer_queued(&held, at, window, cx)), Role::Button, name).into_any_element()
        });
        let item = now.item.id.clone();
        let words = (now.from.is_none()).then(|| {
            labelled(
                pressed(glyph_button(look, "ask-words".into(), "Answer in words", "message-square", Press::Ghost, true).tooltip(tip("Answer in your own words in the message box")), cx, move |this, window, cx| {
                    this.discuss_question(&item, window, cx)
                }),
                Role::Button,
                "Answer in words",
            )
        });
        labelled(div().id("ask-options").flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).children(buttons).children(words), Role::Toolbar, "Answers").into_any_element()
    }

    /// Next or Then: the kind's mark, the question and the started Job it came from. A press brings it to the front.
    fn after_line(&self, said: &'static str, one: &Queued, look: &Look, cx: &Context<Self>) -> AnyElement {
        let ask: Ask = self.ask_of(&one.item);
        let item = one.item.id.clone();
        let line = div()
            .id(SharedString::from(format!("ask-after:{said}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_1))
            .py(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .tab_index(0)
            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .child(div().flex_none().w(look.length(token::SPACE_12)).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(said))
            .child(super::ask_line::ask_tile(look, &format!("after:{said}"), ask))
            .child(div().flex_1().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(one.item.name.clone())))
            .children(one.from.as_ref().map(|(_, title)| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(glyph(look, "corner-down-right", Size::Small, look.color(token::FG_MUTED)))
                    .child(SharedString::from(title.clone()))
            }));
        labelled(pressed(line, cx, move |this, window, cx| this.ask_to_front(&item, window, cx)), Role::Button, format!("{said}: {}", one.item.name)).into_any_element()
    }

    /// An option pressed, or its number: the pick goes to the Job that asked, and the next ask steps up.
    fn answer_queued(&mut self, one: &Queued, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let body = ipc::encode(&AnswerWaiting { session_id: SessionId::carried(one.job().to_string()), item_id: one.item.id.clone(), choice: u32::try_from(at).ok(), text: None, mode: None, fixed: None, extras: Default::default() });
        self.settle_row(&one.item.id, "/sessions/waiting/answer", body.map_err(|why| format!("{why:?}")), window, cx);
        window.focus(&self.dock_focus, cx);
    }

    /// The card's keys: a number answers the option or picks the take, Esc folds the card. The takes keep their own keys.
    fn on_ask_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let queue = self.ask_queue(&id, cx);
        let Some(now) = queue.get(self.front_at(&id, &queue)).cloned() else { return };
        let key = event.keystroke.key.as_str();
        let plain = !event.keystroke.modifiers.modified();
        if !self.dock_focus.contains_focused(window, cx) {
            return;
        }
        if now.item.kind == Kind::Artifact {
            if let Some(artifact) = artifact_in(&now.item).map(str::to_string) {
                let large = self.pages.get(&id).is_some_and(|page| page.cards.parts.any_large());
                if !(key == "escape" && !large) {
                    self.parts_key(&artifact, event, window, cx);
                    return;
                }
            }
        }
        match key {
            "escape" if plain => {
                cx.stop_propagation();
                self.fold_ask(true, window, cx);
            }
            digit if plain && now.item.kind == Kind::Question && digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit()) => {
                let count = self.record(now.job(), cx).and_then(|record| record.waiting_for.iter().find(|one| one.id == now.item.id).map(|one| one.options.len())).unwrap_or(0);
                let n = digit.parse::<usize>().unwrap_or(0);
                if (1..=count).contains(&n) {
                    cx.stop_propagation();
                    self.answer_queued(&now, n - 1, window, cx);
                }
            }
            _ => {}
        }
    }
}
