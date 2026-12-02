//! A plan group as a phase: under its step, what its work must find out, with what proves each and the answer
//! once given, and what is settled for it. The card and the Plan tab draw it through the one track.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Hsla, KeyDownEvent, Role, SharedString, Window};
use ipc::{PlanQuestion, PlanVerdict, SessionPlanGroup};

use std::rc::Rc;

use super::plan_track::Track;
use super::rows::{eyebrow, glyph, mono, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// A question's mark: its glyph, its hue and what its tooltip says.
fn question_look(question: &PlanQuestion) -> (&'static str, Token, &'static str) {
    match question.answer.as_ref().map(|answer| answer.verdict) {
        Some(PlanVerdict::Yes) => ("circle-check", token::STEP_ADVANCED, "Answered yes"),
        Some(PlanVerdict::No) => ("circle-x", token::STEP_FAILED, "Answered no"),
        None => ("circle-question-mark", token::STEP_WAITING, "Not answered"),
    }
}

/// What one piece of evidence is: a page, a commit, or words with nothing to open.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Evidence {
    Page(String),
    Commit(String),
    Words(String),
}

fn evidence_of(text: &str) -> Evidence {
    let text = text.trim();
    if text.starts_with("https://") || text.starts_with("http://") {
        Evidence::Page(text.to_string())
    } else if (7..=40).contains(&text.len()) && text.chars().all(|one| one.is_ascii_hexdigit()) {
        Evidence::Commit(text.to_string())
    } else {
        Evidence::Words(text.to_string())
    }
}

/// A page's address as a line shows it: without its scheme.
fn shown_address(address: &str) -> String {
    address.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string()
}

impl JobView {
    /// The group's questions and decisions, each block only where the group has any.
    pub(super) fn plan_phase(&self, track: &Track<'_>, group: &SessionPlanGroup, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        if group.questions.is_empty() && group.decisions.is_empty() {
            return None;
        }
        let id = format!("{}:phase:{}", track.scope, group.id);
        // A commit opens in the pull request the group lands in, which only this Job's own plan has: the sheet draws others' too.
        let pull = self
            .shown
            .clone()
            .filter(|job| self.record(job, cx).and_then(|record| record.plan.as_ref()).is_some_and(|plan| std::ptr::eq(plan, track.plan)))
            .zip(group.lands_in.pull_request.as_ref().map(|pr| pr.number));
        let questions = (!group.questions.is_empty()).then(|| {
            let rows = group.questions.iter().map(|question| self.question_row(&id, question, pull.clone(), look, cx));
            labelled(block(look, &id, "questions").child(eyebrow(look, "Questions").text_color(look.color(token::FG_SUBTLE))).children(rows), Role::List, "Questions").into_any_element()
        });
        let decisions = (!group.decisions.is_empty()).then(|| {
            let rows = group.decisions.iter().enumerate().map(|(at, decision)| {
                let row = div()
                    .id(SharedString::from(format!("{id}:decision:{at}")))
                    .flex()
                    .items_start()
                    .gap(look.length(token::SPACE_2))
                    .child(mark(look, format!("{id}:decision:{at}:mark"), "lock", look.color(token::FG_MUTED), "Decided"))
                    .child(div().flex_1().min_w_0().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(decision.clone())));
                labelled(row, Role::ListItem, decision.clone()).into_any_element()
            });
            labelled(block(look, &id, "decisions").child(eyebrow(look, "Decisions").text_color(look.color(token::FG_SUBTLE))).children(rows), Role::List, "Decisions").into_any_element()
        });
        Some(div().flex().flex_col().gap(look.length(token::SPACE_2)).children(questions).children(decisions).into_any_element())
    }

    fn question_row(&self, id: &str, question: &PlanQuestion, pull: Option<(SharedString, u64)>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let row_id = format!("{id}:question:{}", question.id);
        let (icon, ink, said) = question_look(question);
        let answer = question.answer.as_ref().map(|answer| {
            let (word, hue) = match answer.verdict {
                PlanVerdict::Yes => ("Yes", look.color(token::STEP_ADVANCED)),
                PlanVerdict::No => ("No", look.color(token::STEP_FAILED)),
            };
            let chip = div()
                .id(SharedString::from(format!("{row_id}:verdict")))
                .flex_none()
                .px(look.length(token::SPACE_2))
                .rounded_full()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(hue.opacity(0.4))
                .bg(hue.opacity(0.16))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(hue)
                .tooltip(tip(said))
                .child(word);
            let links = answer.evidence.iter().enumerate().map(|(at, text)| self.evidence_link(&format!("{row_id}:evidence:{at}"), evidence_of(text), pull.clone(), look, cx));
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_2XS))
                .child(labelled(chip, Role::Image, format!("Answer: {word}")))
                .children(links)
        });
        let row = div()
            .id(SharedString::from(row_id.clone()))
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .child(mark(look, format!("{row_id}:mark"), icon, look.color(ink), said))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1) / 2.)
                    .flex_1()
                    .min_w_0()
                    .child(div().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(question.text.clone())))
                    .child(
                        div()
                            .text_size(look.length(token::TEXT_2XS))
                            .line_height(look.length(token::LEADING_2XS))
                            .text_color(look.color(token::FG_MUTED))
                            .child(SharedString::from(format!("Proved when {}", question.proved_when))),
                    )
                    .children(answer),
            );
        labelled(row, Role::ListItem, question.text.clone()).into_any_element()
    }

    /// One piece of evidence on the answer line: a page opens as a link in words does, a commit in the pull request the group
    /// lands in. A commit with no pull request to open in, and words, are drawn and not pressed.
    fn evidence_link(&self, id: &str, evidence: Evidence, pull: Option<(SharedString, u64)>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (shown, name, said, mono_face): (String, String, &'static str, bool) = match &evidence {
            Evidence::Page(address) => (shown_address(address), address.clone(), "Open the page", false),
            Evidence::Commit(sha) => {
                let short: String = sha.chars().take(7).collect();
                (short.clone(), format!("Commit {short}"), "Open the commit in its pull request", true)
            }
            Evidence::Words(text) => (text.clone(), text.clone(), "", false),
        };
        let act: Option<Rc<dyn Fn(&mut JobView, &mut Window, &mut Context<JobView>)>> = match evidence {
            Evidence::Page(address) => Some(Rc::new(move |this: &mut JobView, window: &mut Window, cx: &mut Context<JobView>| match super::refs::Refs::job_of(&address) {
                Some(job) => this.open_job(job, cx),
                None => {
                    if this.review_open() {
                        this.close_review(window, cx);
                    }
                    if !this.open_pull_address(&address, window, cx) {
                        cx.open_url(&address);
                    }
                }
            })),
            Evidence::Commit(sha) => pull.map(|(job, number)| -> Rc<dyn Fn(&mut JobView, &mut Window, &mut Context<JobView>)> {
                Rc::new(move |this: &mut JobView, window: &mut Window, cx: &mut Context<JobView>| {
                    let Some(found) = this.pulls_of(&job, cx).into_iter().find(|one| one.number == number) else { return };
                    if this.review_open() {
                        this.close_review(window, cx);
                    }
                    this.open_pull(found, window, cx);
                    this.show_commit(sha.clone(), String::new(), window, cx);
                })
            }),
            Evidence::Words(_) => None,
        };
        // A hairline the same as the verdict chip's, clear, so the links and the chip on one line share height and baseline.
        let piece = div()
            .id(SharedString::from(id.to_string()))
            .flex_none()
            .min_w_0()
            .max_w_full()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .when(mono_face, |piece| piece.font_family(mono(look)))
            .child(SharedString::from(shown));
        let Some(act) = act else {
            return labelled(piece.text_color(look.color(token::FG_MUTED)).tooltip(tip(name.clone())), Role::Label, name).into_any_element();
        };
        let by_key = act.clone();
        let link = piece
            .text_color(look.color(token::ACCENT))
            .rounded(look.length(token::RADIUS_SM))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .hover(|style| style.underline())
            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
            .tooltip(tip(said))
            .on_click(cx.listener(move |this, _, window, cx| act(this, window, cx)))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window: &mut Window, cx| {
                let key = &event.keystroke;
                if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
                    cx.stop_propagation();
                    by_key(this, window, cx);
                }
            }));
        labelled(link, Role::Link, name).into_any_element()
    }
}

/// A block of the phase on its tint.
fn block(look: &Look, id: &str, kind: &str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(format!("{id}:{kind}")))
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_1))
        .p(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .bg(look.color(token::BG_SUNKEN))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
}

/// A row's state glyph in a fixed column, centred on the row's first line, with its tooltip.
fn mark(look: &Look, id: String, icon: &'static str, ink: Hsla, said: &'static str) -> AnyElement {
    labelled(
        div()
            .id(SharedString::from(id))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .w(look.length(token::SPACE_4))
            .h(look.length(token::LEADING_XS))
            .tooltip(tip(said))
            .child(glyph(look, icon, Size::Small, ink)),
        Role::Image,
        said,
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_reads_a_page_a_commit_or_words() {
        assert_eq!(evidence_of(" https://example.com/pr/4 "), Evidence::Page("https://example.com/pr/4".into()));
        assert_eq!(evidence_of("1a2b3c4"), Evidence::Commit("1a2b3c4".into()));
        assert_eq!(evidence_of("1a2b3c"), Evidence::Words("1a2b3c".into()));
        assert_eq!(evidence_of("the log shows it"), Evidence::Words("the log shows it".into()));
        assert_eq!(shown_address("https://example.com/pr/4/"), "example.com/pr/4");
    }
}
