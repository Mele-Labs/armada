//! The card a Job that said it is done ends its thread on: Fleet's question, whether the goal was met, over what the Job
//! made, what is still open and its retro (`DoneClaim`, `docs/concepts/session/waiting-on-the-person.md`). Yes answers
//! the Done item. Send back puts the caret in the box: his message is Fleet's No. The retro opens beside it (`retro_pane`).

use std::rc::Rc;

use gpui::{div, prelude::*, Animation, AnimationExt, AnyElement, App, Context, FontWeight, Role, SharedString, Window};
use ipc::{AnswerWaiting, ClaimRetro, DoneClaim, OpenFact, OpenFactKind, SessionId, SessionRecord, WaitingSource};

use super::acts::{button, gated, refusal, Tone};
use super::bands::DONE;
use super::keys::{Card, Run};
use super::retro_pane::{reader_chip, reader_of, Reader, RetroHeld};
use super::rows::{glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};

const QUESTION: &str = "Was the goal met?";
const ANSWER: &str = "/sessions/waiting/answer";
/// What the empty box asks once he pressed Send back.
const MISSING: &str = "What is missing?";
/// The retro row's words where the claim's retro was not kept, before Fleet's own for why.
const NOT_WRITTEN: &str = "The retro could not be written";

/// What the card remembers of one Job.
#[derive(Default)]
pub(super) struct GoalState {
    /// The claim he answered Yes, by its `done_since`, until Fleet refuses the answer.
    yes: Option<String>,
    /// The claim he is sending back, by its `done_since`.
    sent_back: Option<String>,
    pub retro: RetroHeld,
    pub worked: super::retro_worked::WorkedHeld,
}

/// A Job's claim that it is done, off its record.
struct Claim<'a> {
    since: &'a str,
    /// The Done item's id, while there is one.
    item: Option<&'a str>,
    said: Option<&'a DoneClaim>,
}

fn claim_of(record: &SessionRecord) -> Option<Claim<'_>> {
    let since = record.done_since.as_ref()?.as_str();
    let item = record.waiting_for.iter().chain(&record.with_parent).find(|item| item.source == WaitingSource::Done);
    Some(Claim { since, item: item.map(|item| item.id.as_str()), said: item.and_then(|item| item.done.as_ref()) })
}

/// An open fact's glyph and the word its tooltip leads with.
fn kind_of(kind: OpenFactKind) -> (&'static str, &'static str) {
    match kind {
        OpenFactKind::Later => ("clock", "Later"),
        OpenFactKind::PullRequest => ("git-pull-request", "Pull request"),
        OpenFactKind::Watch => ("radar", "Watch"),
        OpenFactKind::Job => ("bot", "Job"),
        OpenFactKind::Ticket => ("ticket", "Ticket"),
        OpenFactKind::Deploy => ("rocket", "Deploy"),
        OpenFactKind::Other => ("circle-dot", "Open"),
        OpenFactKind::Gate => ("lock", "Gate"),
        OpenFactKind::FeatureSections => ("book-open", "Feature sections"),
        OpenFactKind::Picture => ("image", "Picture"),
    }
}

/// An open fact's words on its chip: a follow-up says it is one, and a pull request is its number.
fn fact_said(fact: &OpenFact) -> String {
    match fact.kind {
        OpenFactKind::Later => format!("Later: {}", fact.text),
        OpenFactKind::PullRequest => fact.text.strip_prefix("PR ").unwrap_or(&fact.text).to_string(),
        _ => fact.text.clone(),
    }
}

/// When the Job ends, once he said Yes: after these pull requests, or now.
fn ends_said(open: &[u64]) -> String {
    let named: Vec<String> = open.iter().map(|number| format!("#{number}")).collect();
    match named.as_slice() {
        [] => "Ending the Job".into(),
        [one] => format!("Ends when {one} is merged or closed"),
        [most @ .., last] => format!("Ends when {} and {last} are merged or closed", most.join(", ")),
    }
}

impl JobView {
    /// The claim's `done_since`, which names it.
    pub(super) fn claim_since(&self, id: &str, cx: &App) -> Option<String> {
        self.record(id, cx).and_then(claim_of).map(|claim| claim.since.to_string())
    }

    /// Where the claim's retro stands. One read for this claim stands written after Yes took the item away.
    pub(super) fn retro_stands(&self, id: &str, cx: &App) -> Option<ClaimRetro> {
        let claim = self.record(id, cx).and_then(claim_of)?;
        claim
            .said
            .and_then(|said| said.retro)
            .or_else(|| self.pages.get(id).is_some_and(|page| page.bands.goal.retro.is_of(claim.since)).then_some(ClaimRetro::Written))
    }

    /// The Job's open pull requests where the claim was answered Yes, which it waits for: Fleet takes the item away and
    /// keeps the claim. None where it has not been answered.
    fn ends_after(&self, id: &str, cx: &App) -> Option<Vec<u64>> {
        let record = self.record(id, cx)?;
        let claim = claim_of(record)?;
        let open: Vec<u64> = record.attachments.iter().filter_map(|one| super::pulls::pull_of(record, one, None)).filter(|pull| !pull.ended()).map(|pull| pull.number).collect();
        let said = self.pages.get(id).is_some_and(|page| page.bands.goal.yes.as_deref() == Some(claim.since));
        (said || (claim.item.is_none() && !open.is_empty())).then_some(open)
    }

    /// The card's keys: `⌥↵` says the goal was met, `⌥X` sends the Job back. None while neither button takes a press.
    pub(super) fn done_card(&self, id: &SharedString, cx: &App) -> Option<Card> {
        if self.ends_after(id, cx).is_some() || self.retro_stands(id, cx) == Some(ClaimRetro::Pending) {
            return None;
        }
        let (yes_id, back_id) = (id.clone(), id.clone());
        let yes: Run = Rc::new(move |this, window, cx| this.claim_met(&yes_id, window, cx));
        let back: Run = Rc::new(move |this, window, cx| this.claim_sent_back(&back_id, window, cx));
        Some(Card {
            at: usize::MAX / 2,
            kind: "Done".into(),
            title: QUESTION.into(),
            yes: Some(("Yes, end it".into(), yes)),
            change: None,
            send_back: None,
            no: Some(("Send back".into(), back)),
        })
    }

    /// Yes: Fleet's Done item answered, which ends the Job, or lets it end once its open pull requests are.
    fn claim_met(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some((since, item)) = self.record(id, cx).and_then(claim_of).map(|claim| {
            let since = claim.since.to_string();
            let item = claim.item.map_or_else(|| format!("done:{since}"), str::to_string);
            (since, item)
        }) else {
            return;
        };
        if let Some(page) = self.pages.get_mut(id) {
            page.bands.goal.yes = Some(since);
            page.bands.said.remove(DONE);
        }
        let body = ipc::encode(&AnswerWaiting {
            session_id: SessionId::carried(id.to_string()),
            item_id: item,
            choice: Some(0),
            text: None,
            mode: None,
            fixed: None,
            extras: Default::default(),
        });
        let job = id.clone();
        let done: super::wire::Done = Box::new(move |this, answer, _, cx| {
            if let Err(why) = answer {
                if let Some(page) = this.pages.get_mut(&job) {
                    page.bands.goal.yes = None;
                    page.bands.said.insert(DONE.into(), why.clone().into());
                }
                this.tell_failed("The Job was not ended", why, cx);
            }
            cx.notify();
        });
        self.post(ANSWER.into(), body, window, cx, done);
        cx.notify();
    }

    /// Send back: the caret goes to the box, which asks what is missing. The message he sends is Fleet's No.
    fn claim_sent_back(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let since = self.claim_since(id, cx);
        if let Some(page) = self.pages.get_mut(id) {
            page.bands.goal.sent_back = since;
        }
        self.box_asks(window, cx);
        self.composer.input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// His message went to the Job, which took the claim back: the box asks nothing.
    pub(super) fn claim_told(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.pages.get_mut(id).is_some_and(|page| page.bands.goal.sent_back.take().is_some()) {
            self.box_asks(window, cx);
        }
    }

    /// What the empty box asks: what is missing, while the shown Job's claim is being sent back.
    pub(super) fn box_asks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asks = self.shown.as_ref().is_some_and(|id| {
            let back = self.pages.get(id).and_then(|page| page.bands.goal.sent_back.clone());
            back.is_some() && back == self.claim_since(id, cx)
        });
        self.composer.input.update(cx, |input, cx| input.set_placeholder(if asks { MISSING } else { "" }, window, cx));
    }

    /// The card, the thread's last: the question, the result, what is still open, the retro and the two answers.
    pub(super) fn end_card(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let record = self.record(id, cx)?;
        let claim = claim_of(record)?;
        let target = self.is_target(DONE);
        let retro = self.retro_stands(id, cx);
        let retro_why = claim.said.and_then(|said| said.retro_why.clone());
        let summary = record.done_summary.clone().filter(|text| !text.is_empty());
        let sign_off = record.done_sign_off.clone().filter(|text| !text.is_empty());
        let thumb = self.lead_thumb(id, look, cx);
        let also = self.look_also(id, summary.is_some(), look, cx);
        let words = (summary.is_some() || sign_off.is_some()).then(|| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .children(summary.map(|text| {
                    div()
                        .id("done-summary")
                        .text_color(look.color(token::FG_MUTED))
                        .line_clamp(2)
                        .text_ellipsis()
                        .tooltip(tip(text.clone()))
                        .child(SharedString::from(text))
                }))
                // The agent's own last word, a shade quieter than the summary. The Plex files ship no italic.
                .children(sign_off.map(|text| {
                    labelled(div().id("done-sign-off").text_color(look.color(token::FG_SUBTLE)).truncate().child(SharedString::from(text.clone())), Role::Label, text)
                }))
        });
        let result = (thumb.is_some() || words.is_some()).then(|| div().flex().items_start().gap(look.length(token::SPACE_3)).children(thumb).children(words));
        let open = claim.said.map(|said| said.open.as_slice()).unwrap_or_default();
        let chips: Vec<AnyElement> = open.iter().enumerate().map(|(at, fact)| open_chip(at, fact, look)).collect();
        let ends = self.ends_after(id, cx);
        let foot = match &ends {
            Some(open) => self.ends_line(open, look),
            None => self.claim_acts(id, retro == Some(ClaimRetro::Pending), target, look, cx),
        };
        let said = self.pages.get(id).and_then(|page| page.bands.said.get(DONE).cloned());
        let aim = DONE.to_string();
        Some(
            labelled(
                div()
                    .id("done-body")
                    // Out past the words to the composer's edge, as the thread's other cards reach.
                    .mx(-super::bleed(look))
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_3))
                    .p(look.length(token::SPACE_4))
                    .rounded(look.length(token::RADIUS_LG))
                    .bg(look.color(token::FG_DEFAULT).opacity(0.04))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::FG_DEFAULT).opacity(0.07))
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.aim(&aim);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .text_size(look.length(token::TEXT_BASE))
                            .line_height(look.length(token::LEADING_BASE))
                            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                            .text_color(look.color(token::FG_DEFAULT))
                            .child(QUESTION),
                    )
                    .children(super::done::lead_lines(id, look, cx))
                    .children(result)
                    .children(also)
                    .children((!chips.is_empty()).then(|| labelled(div().id("done-open").flex().flex_wrap().gap(look.length(token::SPACE_1)).children(chips), Role::List, "Still open")))
                    .children(retro.map(|stands| self.retro_row(id, stands, retro_why, look, cx)))
                    .child(foot)
                    .children(said.map(|why| refusal(look, DONE, why))),
                Role::Region,
                QUESTION,
            )
            .into_any_element(),
        )
    }

    /// Yes and Send back. While the retro is being written both stand dimmed and take no press.
    fn claim_acts(&self, id: &SharedString, writing: bool, target: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let on = !writing;
        let key = |chip: &'static str| (target && on).then_some(chip);
        let (yes_id, back_id) = (id.clone(), id.clone());
        let why = |said: &'static str| if on { said } else { "The retro is being written" };
        gated(
            div()
                .id("done-acts")
                .flex()
                .flex_none()
                .gap(look.length(token::SPACE_2))
                .child(labelled(
                    button(look, "done-yes", "Yes, end it", Tone::Primary, false, key("\u{2325}\u{21b5}"), on)
                        .tooltip(tip(why("Ends the Job. With a pull request open, it ends once that is merged or closed.")))
                        .when(on, |press| press.tab_index(0).focus_visible(|style| style.border_color(look.color(token::FG_DEFAULT))).on_click(cx.listener(move |this, _, window, cx| this.claim_met(&yes_id, window, cx)))),
                    Role::Button,
                    "Yes, end it",
                ))
                .child(labelled(
                    button(look, "done-back", "Send back", Tone::Secondary, false, key("\u{2325}X"), on)
                        .tooltip(tip(why("Your next message says what is missing, and the Job goes on.")))
                        .when(on, |press| press.tab_index(0).focus_visible(|style| style.border_color(look.color(token::FG_DEFAULT))).on_click(cx.listener(move |this, _, window, cx| this.claim_sent_back(&back_id, window, cx)))),
                    Role::Button,
                    "Send back",
                )),
            self.off_to(id, ANSWER, cx),
        )
        .into_any_element()
    }

    /// Where the buttons stood, once he said Yes.
    fn ends_line(&self, open: &[u64], look: &Look) -> AnyElement {
        let said = ends_said(open);
        labelled(
            div()
                .id("done-ends")
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .min_h(look.length(token::H_CONTROL))
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_MUTED))
                .child(glyph(look, if open.is_empty() { "check" } else { "git-merge" }, Size::Small, look.color(token::STATUS_HANDED_IN)))
                .child(SharedString::from(said.clone())),
            Role::Status,
            said,
        )
        .into_any_element()
    }

    /// The retro's one row: being written, not written and why, or whose items it holds, where a press opens it beside
    /// the thread.
    fn retro_row(&self, id: &SharedString, stands: ClaimRetro, why: Option<String>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let row = div()
            .id("done-retro")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .min_h(look.length(token::H_ROW))
            .px(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_BASE))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_MUTED));
        let bones = |wide: f32| crate::settings::view::bone(look, look.length(token::SPACE_12) * wide, look.length(token::SPACE_3));
        match stands {
            ClaimRetro::Pending => {
                let mark = glyph(look, "loader-circle", Size::Small, look.color(token::STATUS_RUNNING)).with_animation(
                    "done-retro-writing",
                    Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.35, 1.)),
                    |mark, at| mark.opacity(at),
                );
                labelled(row.child(mark).child("Writing the retro").child(div().flex_1()).child(bones(1.5)).child(bones(1.)), Role::Status, "Writing the retro").into_any_element()
            }
            ClaimRetro::Failed => {
                let said = not_written(why.as_deref());
                // Fleet's words can run past a line: the row grows to hold them.
                let words = div().flex_1().min_w_0().child(SharedString::from(said.clone()));
                labelled(row.py(look.length(token::SPACE_1)).child(glyph(look, "scroll-text", Size::Small, look.color(token::STATUS_COMPLETED_FAILED))).child(words), Role::Status, said)
                    .into_any_element()
            }
            ClaimRetro::Written => {
                let readers: Vec<AnyElement> = match self.pages.get(id).map(|page| &page.bands.goal.retro) {
                    Some(held) if held.reading() => vec![bones(1.).into_any_element(), bones(1.5).into_any_element()],
                    Some(held) => {
                        let items = held.items();
                        let back = items.iter().any(|item| item.reopened.is_some()).then(|| super::records::chip(look, token::STATUS_COMPLETED_FAILED, super::retro_pane::BACK_AGAIN).into_any_element());
                        let rest = [Reader::You, Reader::FutureJobs, Reader::FirstMate]
                            .into_iter()
                            .filter(|reader| items.iter().any(|item| item.reopened.is_none() && reader_of(item) == *reader))
                            .map(|reader| reader_chip(look, reader, None).into_any_element());
                        back.into_iter().chain(rest).collect()
                    }
                    None => Vec::new(),
                };
                let job = id.clone();
                labelled(
                    row.tab_index(0)
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                        .tooltip(tip("Opens the retro beside the thread"))
                        .child(glyph(look, "scroll-text", Size::Small, look.color(token::FG_MUTED)))
                        .child(div().text_color(look.color(token::FG_DEFAULT)).child("Retro"))
                        .children(readers)
                        .child(div().flex_1())
                        .child(glyph(look, "chevron-right", Size::Small, look.color(token::FG_MUTED)))
                        .on_click(cx.listener(move |this, _, window, cx| this.open_retro(&job, window, cx))),
                    Role::Button,
                    "Retro",
                )
                .into_any_element()
            }
        }
    }
}

/// The line of a retro that was not kept, with Fleet's words for why where it kept them.
fn not_written(why: Option<&str>) -> String {
    match why.map(str::trim).filter(|why| !why.is_empty()) {
        Some(why) => format!("{NOT_WRITTEN}: {why}"),
        None => NOT_WRITTEN.to_string(),
    }
}

/// One fact still open, as a small chip: its kind's glyph, its words and where it stands.
fn open_chip(at: usize, fact: &OpenFact, look: &Look) -> AnyElement {
    let (icon, word) = kind_of(fact.kind);
    let said = fact_said(fact);
    let name = match &fact.state {
        Some(state) => format!("{said}, {state}"),
        None => said.clone(),
    };
    let whole = match &fact.state {
        Some(state) => format!("{word}: {}, {state}", fact.text),
        None => format!("{word}: {}", fact.text),
    };
    labelled(
        div()
            .id(SharedString::from(format!("done-open:{at}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .max_w(look.length(token::SPACE_12) * 6.)
            .h(look.length(token::H_BADGE))
            .px(look.length(token::SPACE_2))
            .rounded_full()
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_BASE))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .text_color(look.color(token::FG_DEFAULT))
            .tooltip(tip(whole))
            .child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED)))
            .child(div().min_w_0().truncate().child(SharedString::from(said)))
            .children(fact.state.clone().map(|state| div().flex_none().text_color(look.color(token::FG_MUTED)).child(SharedString::from(state)))),
        Role::ListItem,
        name,
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::{px, size, Role};

    use super::super::parts_fold::{drawn, rooted_job};
    use super::QUESTION;

    const LINE: &str = "Two rings, one number each, zero squinting.";

    fn bounds(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> gpui::Bounds<gpui::Pixels> {
        cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds))
            .unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    #[gpui::test]
    fn the_done_card_ends_on_the_agents_sign_off_bare(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job(cx, "done-card", "mock-41", size(px(1440.), px(900.)), |_| {});
        let card = bounds(cx, Role::Region, QUESTION);
        let line = bounds(cx, Role::Label, LINE);
        assert!(card.contains(&line.origin), "the line is on the done card, with no label or quotes around it");
    }

    #[gpui::test]
    fn a_retro_that_was_not_kept_says_fleets_words_for_why_on_the_card(cx: &mut gpui::TestAppContext) {
        let why = "the answer would not read: trailing characters at line 3 column 1";
        let (_, cx) = rooted_job(cx, "done-card", "mock-41", size(px(1440.), px(900.)), |jobs| {
            for item in jobs.iter_mut().flat_map(|job| job.waiting_for.iter_mut()).filter_map(|item| item.done.as_mut()) {
                item.retro = Some(ipc::ClaimRetro::Failed);
                item.retro_why = Some(why.to_string());
            }
        });
        let said = format!("The retro could not be written: {why}");
        assert!(drawn(cx, Role::Status, &said), "the card says why the retro was not kept");
        let card = bounds(cx, Role::Region, QUESTION);
        assert!(card.contains(&bounds(cx, Role::Status, &said).origin), "on the card");
    }

    #[gpui::test]
    fn a_done_card_without_a_sign_off_draws_no_line(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job(cx, "done-card", "mock-41", size(px(1440.), px(900.)), |jobs| {
            jobs.iter_mut().for_each(|job| job.done_sign_off = None);
        });
        assert!(drawn(cx, Role::Region, QUESTION), "the card stands");
        assert!(!drawn(cx, Role::Label, LINE), "with no line where the agent gave none");
    }
}
