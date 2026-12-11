//! The ask on the Needs you card for one pull request whose fix round left something (`WaitingSource::CheckLeftovers`,
//! `ipc::CheckLeftovers`, `docs/concepts/pull-review.md`): the card heads it with its kind and the PR, and this draws its
//! answers, a line on what the Job fixed and whether the merge is held, and each finding left as one row that opens.
//! Open, a finding shows its detail, its lines at the head, the Job's dispute, and his acts: Agree, waive and Disagree,
//! send back on a dispute, Waive… and Send back to Job on any other, and Dismiss and Discuss on both: Dismiss takes it off
//! the card and tells the Job nothing, and Discuss quotes it into the box.
//! Its file opens the PR's Files. Checks held at the cap show Run them. A press settles the finding on the card at once;
//! a refusal takes that back and says Fleet's reason under it.

use gpui::{div, prelude::*, AnyElement, Context, Role, SharedString, Window};
use ipc::{CheckLeftover, CheckLeftovers, DismissCheckFinding, FindingMark, ReleaseCheckCap, RuleOnDispute, SendBackCheckFinding, WaiveCheckFinding, WaitingSource};

use super::acts::{button, refusal, Tone};
use super::dock::RowBoxFor;
use super::rows::{glyph, mono, tip, Size};
use super::JobView;
use crate::card::press::pressed;
use crate::labels::labelled;
use crate::look::{token, Look};

pub(super) const WAIVE: &str = "/review_checks/waive";
pub(super) const SEND_BACK: &str = "/review_checks/send_back";
pub(super) const DISPUTE: &str = "/review_checks/dispute";
pub(super) const RELEASE_CAP: &str = "/review_checks/release_cap";
pub(super) const DISMISS: &str = "/review_checks/dismiss";

/// What became of a finding on the card, until Fleet raises the card again without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Settled {
    Waived,
    SentBack,
    Dismissed,
}

/// The key a finding is held under: its item, then the finding's id.
fn key_of(item: &str, finding: &str) -> String {
    format!("{item}|{finding}")
}

/// The item and finding a key names.
pub(super) fn split_key(key: &str) -> Option<(&str, &str)> {
    key.split_once('|')
}

/// The card's line under its title: what the Job fixed, and whether the merge is held.
pub(super) fn round_said(card: &CheckLeftovers) -> String {
    let fixed = match card.fixed {
        0 => "The Job fixed none.".to_string(),
        1 => "The Job fixed 1 finding.".to_string(),
        n => format!("The Job fixed {n} findings."),
    };
    let merge = if card.merge_held { "The merge is held." } else { "The merge is not held." };
    format!("{fixed} {merge}")
}

/// Where a finding is, as `path:start–end`.
fn place_said(one: &CheckLeftover) -> Option<String> {
    let place = one.place.as_ref()?;
    Some(if place.end > place.start { format!("{}:{}\u{2013}{}", place.path, place.start, place.end) } else { format!("{}:{}", place.path, place.start) })
}

/// A finding's lines at the head, numbered from where its place starts, in a sunken block.
fn code_block(look: &Look, key: &str, lines: &str, start: u64) -> AnyElement {
    let rows = lines.lines().enumerate().map(|(at, line)| {
        div()
            .flex()
            .gap(look.length(token::SPACE_3))
            .child(div().flex_none().w(look.length(token::SPACE_8)).flex().justify_end().text_color(look.color(token::FG_SUBTLE)).child(SharedString::from((start + at as u64).to_string())))
            .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(line.to_string())))
    });
    labelled(
        div()
            .id(SharedString::from(format!("leftover-code:{key}")))
            .flex()
            .flex_col()
            .px(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(token::BG_SUNKEN))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .font_family(mono(look))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_SM))
            .children(rows),
        Role::Group,
        format!("Lines {start} on"),
    )
    .into_any_element()
}

/// The cap line: the checks wait at this PR's cap, in dollars where the rule names it.
pub(super) fn cap_said(card: &CheckLeftovers) -> String {
    match card.cap_cents {
        Some(cents) => format!("Checks held at this PR's ${}.{:02} cap", cents / 100, cents % 100),
        None => "Checks held at this PR's cost cap".to_string(),
    }
}

/// What Discuss quotes into the box: the PR, the tool, the place and the finding.
pub(super) fn discuss_said(card: &CheckLeftovers, one: &CheckLeftover) -> String {
    match place_said(one) {
        Some(place) => format!("About PR #{}, {}, {place}: {}", card.number, one.tool, one.title),
        None => format!("About PR #{}, {}: {}", card.number, one.tool, one.title),
    }
}

impl JobView {
    /// The card an item holds, off the Job's record.
    fn leftovers_of<'a>(&self, id: &str, item: &str, cx: &'a gpui::App) -> Option<&'a CheckLeftovers> {
        self.record(id, cx)?.waiting_for.iter().find(|one| one.id == item && one.source == WaitingSource::CheckLeftovers)?.check_leftovers.as_ref()
    }

    /// The leftovers ask's answers on the Needs you card and in the sheet, under its kind and the PR as its question: what the
    /// Job fixed and whether the merge is held, the cap's release where runs wait at it, then each finding left with its acts.
    /// None where the item carries no card.
    pub(super) fn leftovers_answers(&self, job: &str, item: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let card = self.leftovers_of(job, item, cx)?;
        let id = SharedString::from(job.to_string());
        let said = round_said(card);
        let line = labelled(
            div().id(SharedString::from(format!("leftovers-round:{item}"))).text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(said.clone())),
            Role::Status,
            said,
        );
        let cap = card.held_at_cap.then(|| self.leftovers_cap(&id, item, card, look, cx));
        let findings: Vec<AnyElement> = card.findings.iter().map(|one| self.leftover(&id, item, card, one, look, cx)).collect();
        Some(
            div()
                .id(SharedString::from(format!("leftovers:{item}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .child(line)
                .children(cap)
                .child(labelled(div().id(SharedString::from(format!("leftovers-list:{item}"))).flex().flex_col().children(findings), Role::List, "Findings left"))
                .into_any_element(),
        )
    }

    /// Runs held at the cap: the line that says so, and the press that lets them go on.
    fn leftovers_cap(&self, id: &SharedString, item: &str, card: &CheckLeftovers, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (job, item_at, repository, number) = (id.clone(), item.to_string(), card.repository.clone(), card.number);
        let released = self.dock_of(id).is_some_and(|dock| dock.leftovers_released.contains(item));
        let said_key = format!("leftovers-cap:{item}");
        let refused = self.dock_of(id).and_then(|dock| dock.said.get(&said_key).cloned());
        let held = cap_said(card);
        let words = if released { "Runs go on until the next push" } else { held.as_str() };
        let press = (!released).then(|| {
            labelled(
                button(look, SharedString::from(format!("leftovers-release:{item}")), "Run them", Tone::Secondary, false, None, true)
                    .tab_index(0)
                    .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                    .tooltip(tip("Runs the held checks past the cap until the next push"))
                    .on_click(cx.listener(move |this, _, window, cx| this.release_leftovers_cap(&job, &item_at, &repository, number, window, cx))),
                Role::Button,
                "Run them",
            )
        });
        let line = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(token::BG_SUNKEN))
            .child(glyph(look, if released { "circle-play" } else { "circle-pause" }, Size::Small, look.color(if released { token::STATUS_RUNNING } else { token::STATUS_AWAITING_REVIEW })))
            // The press goes under the words where the column is too narrow for both on one line.
            .child(div().flex_1().min_w(look.length(token::SPACE_12) * 4.).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(words.to_string())))
            .children(press);
        let line = labelled(line.id(SharedString::from(format!("leftovers-cap-line:{item}"))), Role::Status, words.to_string()).into_any_element();
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(line)
            .children(refused.map(|why| refusal(look, &said_key, why)))
            .into_any_element()
    }

    /// One finding as a row that opens: its dot, title, tool and weight, place, and a Disputed chip where the Job
    /// disputes it. Open, its detail, its lines at the head, the Job's dispute and his acts on it.
    fn leftover(&self, id: &SharedString, item: &str, card: &CheckLeftovers, one: &CheckLeftover, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = key_of(item, &one.id);
        let open = self.dock_of(id).is_some_and(|dock| dock.leftovers_open.contains(&key));
        let weight = if one.blocking { "Blocking" } else { "Advisory" };
        let (hue, ground) = if one.blocking { (token::STATUS_COMPLETED_FAILED, token::STATUS_COMPLETED_FAILED_BG) } else { (token::STATUS_AWAITING_REVIEW, token::STATUS_AWAITING_REVIEW_BG) };
        let dot = div()
            .id(SharedString::from(format!("leftover-dot:{key}")))
            .flex_none()
            .flex()
            .items_center()
            .h(look.length(token::LEADING_SM))
            .child(div().size(look.length(token::SPACE_2)).rounded_full().bg(look.color(hue)))
            .tooltip(tip(if one.blocking { "Blocking: holds the merge while it is open" } else { "Advisory: does not hold the merge" }));
        let weighed = crate::card::press::chip(format!("{} \u{b7} {weight}", one.tool), look.color(hue), look.color(ground), look);
        let disputed = one.mark == FindingMark::Disputed;
        let disputed_chip = disputed.then(|| {
            div()
                .id(SharedString::from(format!("leftover-disputed:{key}")))
                .flex_none()
                .child(crate::card::press::chip("Disputed", look.color(token::ACCENT), look.color(token::ACCENT_MUTED), look))
                .tooltip(tip("The Job disputes this one, and you rule on it"))
        });
        let place = place_said(one).map(|place| self.leftover_place(id, card, one, &key, place, look, cx));
        let toggled = key.clone();
        let row = div()
            .id(SharedString::from(format!("leftover-row:{key}")))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .tab_index(0)
            .focus_visible(|style| style.bg(look.color(token::BG_HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_leftover(&toggled, cx)))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(look.length(token::SPACE_2))
                    .child(dot)
                    .child(div().flex_1().min_w_0().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(one.title.clone())))
                    .child(div().flex_none().flex().items_center().h(look.length(token::LEADING_SM)).child(glyph(look, if open { "chevron-down" } else { "chevron-right" }, Size::Small, look.color(token::FG_MUTED)))),
            )
            // The chips and the file go under the title, so a narrow card keeps the title whole.
            .child(div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).pl(look.length(token::SPACE_4)).child(weighed).children(disputed_chip).children(place));
        let row = labelled(row, Role::Button, format!("{} {}", if open { "Hide" } else { "Show" }, one.title));
        let body = open.then(|| self.leftover_open(id, item, card, one, &key, disputed, look, cx));
        let name = format!("{}, {} {weight}, {}", one.title, one.tool, place_said(one).unwrap_or_default());
        labelled(
            div()
                .id(SharedString::from(format!("leftover:{key}")))
                .flex()
                .flex_col()
                .py(look.length(token::SPACE_1))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(row)
                .children(body),
            Role::ListItem,
            name.trim_end_matches(", ").to_string(),
        )
        .into_any_element()
    }

    /// A finding's place, pressed to open the PR's Files at its file.
    #[allow(clippy::too_many_arguments)]
    fn leftover_place(&self, id: &SharedString, card: &CheckLeftovers, one: &CheckLeftover, key: &str, place: String, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (job, number, at) = (id.clone(), card.number, one.place.clone());
        labelled(
            div()
                .id(SharedString::from(format!("leftover-file:{key}")))
                .flex_none()
                .px(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_SM))
                .font_family(mono(look))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::ACCENT))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tab_index(0)
                .focus_visible(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip("Opens this file in the PR's Files"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    if let Some(at) = &at {
                        this.open_leftover_file(&job, number, at, window, cx);
                    }
                }))
                .child(SharedString::from(place.clone())),
            Role::Link,
            place,
        )
        .into_any_element()
    }

    /// An open finding: its detail, its lines, the Job's dispute, and his acts.
    #[allow(clippy::too_many_arguments)]
    fn leftover_open(&self, id: &SharedString, item: &str, card: &CheckLeftovers, one: &CheckLeftover, key: &str, disputed: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let detail = (!one.detail.is_empty() && one.detail != one.title).then(|| div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(one.detail.clone())));
        let code = one.lines.as_deref().zip(one.place.as_ref()).map(|(lines, place)| code_block(look, key, lines, place.start));
        let dispute = disputed.then(|| {
            let why = one.why.clone().unwrap_or_default();
            labelled(
                div()
                    .id(SharedString::from(format!("leftover-dispute:{key}")))
                    .px(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_MD))
                    .bg(look.color(token::BG_SUNKEN))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(format!("Job disputes: {why}"))),
                Role::Note,
                format!("Job disputes: {why}"),
            )
        });
        let settled = self.dock_of(id).and_then(|dock| dock.leftovers.get(key).copied());
        let acts = match settled {
            Some(done) => {
                let said = match done {
                    Settled::Waived => "Waived",
                    Settled::SentBack => "Sent back to the Job",
                    Settled::Dismissed => "Dismissed",
                };
                let icon = match done {
                    Settled::Waived => "circle-check",
                    Settled::SentBack => "undo-2",
                    Settled::Dismissed => "x",
                };
                labelled(
                    div()
                        .id(SharedString::from(format!("leftover-settled:{key}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_XS))
                        .text_color(look.color(token::FG_MUTED))
                        .child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED)))
                        .child(said),
                    Role::Status,
                    format!("{}, {said}", one.title),
                )
                .into_any_element()
            }
            None => self.leftover_acts(id, item, card, one, disputed, look, cx),
        };
        let said_key = format!("leftover:{key}");
        let refused = self.dock_of(id).and_then(|dock| dock.said.get(&said_key).cloned());
        let waiving = self.row_box_under(id, key, look, cx).map(|area| self.waive_in_view(id, area, look));
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .pl(look.length(token::SPACE_6))
            .pr(look.length(token::SPACE_2))
            .pb(look.length(token::SPACE_2))
            .children(detail)
            .children(code)
            .children(dispute)
            .child(div().pt(look.length(token::SPACE_1)).child(acts))
            .children(self.explain_talk(&format!("finding:{key}"), look, cx))
            .children(waiving)
            .children(refused.map(|why| refusal(look, &said_key, why)))
            .into_any_element()
    }

    /// The Waive box, brought into view on the Needs you card for a few draws after it opens: it opens under its finding,
    /// which may stand at the card's foot.
    fn waive_in_view(&self, id: &SharedString, area: AnyElement, look: &Look) -> AnyElement {
        let Some(dock) = self.dock_of(id) else { return area };
        let (scroll, left, gap) = (dock.ask_scroll.clone(), dock.ask_reveal.clone(), look.length(token::SPACE_4));
        let watch = gpui::canvas(
            move |bounds, window, _| {
                if left.get() == 0 || scroll.bounds().size.height <= gpui::px(0.) {
                    return;
                }
                left.set(left.get() - 1);
                let below = bounds.bottom() - scroll.bounds().bottom() + gap;
                if below > gpui::px(0.) {
                    let at = scroll.offset();
                    scroll.set_offset(gpui::point(at.x, at.y - below));
                    window.refresh();
                } else {
                    left.set(0);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div().relative().child(area).child(watch).into_any_element()
    }

    /// A finding's acts: on a dispute, Agree, waive and Disagree, send back; on any other, Waive… and Send back to Job. Dismiss
    /// and Discuss follow on both.
    #[allow(clippy::too_many_arguments)]
    fn leftover_acts(&self, id: &SharedString, item: &str, card: &CheckLeftovers, one: &CheckLeftover, disputed: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = key_of(item, &one.id);
        let act = |name: &'static str, said: &'static str, sentence: &'static str, tone: Tone, run: Box<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)>| {
            labelled(
                button(look, SharedString::from(format!("{name}:{key}")), said, tone, false, None, true)
                    .tab_index(0)
                    .focus_visible(|style| style.border_color(look.color(token::FG_DEFAULT)))
                    .tooltip(tip(sentence))
                    .on_click(cx.listener(move |this, _, window, cx| run(this, window, cx))),
                Role::Button,
                format!("{said}, {}", one.title),
            )
        };
        let (job, repository, number, finding) = (id.clone(), card.repository.clone(), card.number, one.id.clone());
        let (j3, r3, f3, i3) = (job.clone(), repository.clone(), finding.clone(), item.to_string());
        let dismiss = act("leftover-dismiss", "Dismiss", "Takes it off this card. The Job is not told.", Tone::Secondary, Box::new(move |this, window, cx| this.dismiss_leftover(&j3, &i3, &r3, number, &f3, window, cx)));
        let (first, second) = if disputed {
            let (j1, r1, f1, i1) = (job.clone(), repository.clone(), finding.clone(), item.to_string());
            let (j2, r2, f2, i2) = (job, repository, finding, item.to_string());
            (
                act("leftover-agree", "Agree, waive", "Waives it with the Job's reason", Tone::Primary, Box::new(move |this, window, cx| this.rule_leftover(&j1, &i1, &r1, number, &f1, true, window, cx))),
                act("leftover-disagree", "Disagree, send back", "Sends it back to the Job for one more round", Tone::Secondary, Box::new(move |this, window, cx| this.rule_leftover(&j2, &i2, &r2, number, &f2, false, window, cx))),
            )
        } else {
            let open = key.clone();
            let (j2, r2, f2, i2) = (job, repository, finding, item.to_string());
            (
                act(
                    "leftover-waive",
                    "Waive\u{2026}",
                    "Clears it with a line of reason kept with the PR",
                    Tone::Secondary,
                    Box::new(move |this, window, cx| {
                        this.open_row_box(&open, RowBoxFor::Waive, window, cx);
                        if let Some(dock) = this.dock_mut() {
                            dock.ask_reveal.set(super::dock::REVEAL_DRAWS);
                        }
                    }),
                ),
                act("leftover-send-back", "Send back to Job", "Sends it back to the Job for one more round", Tone::Secondary, Box::new(move |this, window, cx| this.send_back_leftover(&j2, &i2, &r2, number, &f2, window, cx))),
            )
        };
        let quote = discuss_said(card, one);
        let discuss = act("leftover-discuss", "Discuss", "Talk about this finding with the Job", Tone::Secondary, Box::new(move |this, window, cx| this.quote(&quote, window, cx)));
        // Explain stands at the row's right edge, so it keeps one column down every open finding whatever its two acts say.
        let ask = self.explain_ask(format!("finding:{key}"), one.title.clone(), id.to_string(), Some(item.to_string()), cx);
        let explain = labelled(
            pressed(super::explain::small_button(look, SharedString::from(format!("leftover-explain:{key}")), Tone::Secondary), cx, move |this, window, cx| this.explain(ask.clone(), window, cx)),
            Role::Button,
            format!("Explain, {}", one.title),
        );
        div().flex().flex_wrap().gap(look.length(token::SPACE_2)).child(first).child(second).child(dismiss).child(discuss).child(div().ml_auto().child(explain)).into_any_element()
    }

    /// A finding's row pressed: it opens, or shuts where it was open.
    fn toggle_leftover(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(dock) = self.dock_mut() {
            if !dock.leftovers_open.remove(key) {
                dock.leftovers_open.insert(key.to_string());
            }
        }
        cx.notify();
    }

    /// A finding's place pressed: the PR's panel opens on Files at its file, with its lines marked.
    fn open_leftover_file(&mut self, job: &str, number: u64, place: &ipc::ReviewPlace, window: &mut Window, cx: &mut Context<Self>) {
        let pull = self.pull_numbered(job, number, cx);
        self.open_pull_at(pull, &place.path, place.start, place.end, window, cx);
    }

    /// Mark a finding settled on the card now, and post the act; a refusal takes the mark back and says why.
    #[allow(clippy::too_many_arguments)]
    fn settle_leftover(&mut self, job: &SharedString, item: &str, finding: &str, done: Settled, route: &'static str, body: Result<String, String>, window: &mut Window, cx: &mut Context<Self>) {
        let key = key_of(item, finding);
        if let Some(page) = self.pages.get_mut(job) {
            page.dock.leftovers.insert(key.clone(), done);
            page.dock.said.remove(&format!("leftover:{key}"));
        }
        let back = job.clone();
        self.post_with(
            job.clone(),
            route,
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&back) {
                    page.dock.leftovers.remove(&key);
                    page.dock.said.insert(format!("leftover:{key}"), why);
                }
                cx.notify();
            },
            window,
            cx,
        );
        cx.notify();
    }

    /// Agree waives the finding with the Job's reason; Disagree sends it back.
    #[allow(clippy::too_many_arguments)]
    fn rule_leftover(&mut self, job: &SharedString, item: &str, repository: &str, number: u64, finding: &str, agree: bool, window: &mut Window, cx: &mut Context<Self>) {
        let body = ipc::encode(&RuleOnDispute { repository: repository.to_string(), number, finding: finding.to_string(), agree }).map_err(|why| format!("{why:?}"));
        self.settle_leftover(job, item, finding, if agree { Settled::Waived } else { Settled::SentBack }, DISPUTE, body, window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn send_back_leftover(&mut self, job: &SharedString, item: &str, repository: &str, number: u64, finding: &str, window: &mut Window, cx: &mut Context<Self>) {
        let body = ipc::encode(&SendBackCheckFinding { repository: repository.to_string(), number, finding: finding.to_string() }).map_err(|why| format!("{why:?}"));
        self.settle_leftover(job, item, finding, Settled::SentBack, SEND_BACK, body, window, cx);
    }

    /// Dismiss: the finding is off the card, and the Job is not told.
    #[allow(clippy::too_many_arguments)]
    fn dismiss_leftover(&mut self, job: &SharedString, item: &str, repository: &str, number: u64, finding: &str, window: &mut Window, cx: &mut Context<Self>) {
        let body = ipc::encode(&DismissCheckFinding { repository: repository.to_string(), number, finding: finding.to_string() }).map_err(|why| format!("{why:?}"));
        self.settle_leftover(job, item, finding, Settled::Dismissed, DISMISS, body, window, cx);
    }

    /// Enter in the Waive box: the finding is waived with his line. A blank line sends nothing.
    pub(super) fn waive_leftover(&mut self, key: &str, reason: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let reason = reason.trim().to_string();
        let Some((item, finding)) = split_key(key) else { return };
        let Some(card) = self.leftovers_of(&job, item, cx).cloned() else { return };
        if reason.is_empty() {
            return;
        }
        let body = ipc::encode(&WaiveCheckFinding { repository: card.repository, number: card.number, finding: finding.to_string(), reason }).map_err(|why| format!("{why:?}"));
        let (item, finding) = (item.to_string(), finding.to_string());
        self.settle_leftover(&job, &item, &finding, Settled::Waived, WAIVE, body, window, cx);
    }

    fn release_leftovers_cap(&mut self, job: &SharedString, item: &str, repository: &str, number: u64, window: &mut Window, cx: &mut Context<Self>) {
        let said_key = format!("leftovers-cap:{item}");
        if let Some(page) = self.pages.get_mut(job) {
            page.dock.leftovers_released.insert(item.to_string());
            page.dock.said.remove(&said_key);
        }
        let body = ipc::encode(&ReleaseCheckCap { repository: repository.to_string(), number }).map_err(|why| format!("{why:?}"));
        let (back, item) = (job.clone(), item.to_string());
        self.post_with(
            job.clone(),
            RELEASE_CAP,
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&back) {
                    page.dock.leftovers_released.remove(&item);
                    page.dock.said.insert(said_key, why);
                }
                cx.notify();
            },
            window,
            cx,
        );
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(fixed: u32, merge_held: bool) -> CheckLeftovers {
        CheckLeftovers { repository: "armada".into(), number: 212, title: "Add invoice export".into(), findings: Vec::new(), fixed, merge_held, held_at_cap: false, cap_cents: None }
    }

    #[test]
    fn the_round_line_says_what_the_job_fixed_and_whether_the_merge_is_held() {
        assert_eq!(round_said(&card(3, true)), "The Job fixed 3 findings. The merge is held.");
        assert_eq!(round_said(&card(1, false)), "The Job fixed 1 finding. The merge is not held.");
        assert_eq!(round_said(&card(0, true)), "The Job fixed none. The merge is held.");
    }

    #[test]
    fn the_cap_line_names_the_rules_cap_in_dollars() {
        assert_eq!(cap_said(&CheckLeftovers { cap_cents: Some(400), ..card(0, false) }), "Checks held at this PR's $4.00 cap");
        assert_eq!(cap_said(&CheckLeftovers { cap_cents: Some(1250), ..card(0, false) }), "Checks held at this PR's $12.50 cap");
        assert_eq!(cap_said(&card(0, false)), "Checks held at this PR's cost cap");
    }

    const JOB: &str = "mock-02";
    const ROW: &str = "Date filter built by string concatenation";

    /// The leftovers Job on screen with its card the only ask, so the Needs you card shows it.
    fn on_screen(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let mut jobs = crate::mock::jobs("check-leftovers").expect("the fixture decodes");
        jobs.iter_mut().find(|job| job.id.as_str() == JOB).expect("the scenario holds the Job").waiting_for.retain(|one| one.source == WaitingSource::CheckLeftovers);
        let threads = crate::mock::threads("check-leftovers").expect("the threads decode");
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&jobs, cx));
        let (view, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1200.)));
        list.update(cx, |list, cx| list.open(JOB.into(), cx));
        fresh(cx);
        (view, cx)
    }

    /// Draw again with the label book emptied first, so only this frame's names stand in it.
    fn fresh(cx: &mut gpui::VisualTestContext) {
        super::super::parts_fold::redraw(cx);
        cx.update(|_, cx| cx.set_global(crate::labels::LabelBook::default()));
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn drawn(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> bool {
        super::super::parts_fold::drawn(cx, role, name)
    }

    /// A press in the middle of what the window drew under this role and name.
    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let at = cx
            .update(|window, cx| cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name).map(|one| one.bounds)))
            .unwrap_or_else(|| panic!("{name} is drawn"));
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        fresh(cx);
    }

    #[gpui::test]
    fn each_finding_starts_shut_and_a_press_opens_and_shuts_it(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = on_screen(cx);
        assert!(drawn(cx, Role::Button, &format!("Show {ROW}")), "the row is drawn shut");
        assert!(drawn(cx, Role::Link, "src/db/export.rs:48\u{2013}52"), "its file stands on the row");
        assert!(!drawn(cx, Role::Group, "Lines 48 on"), "no lines while it is shut");
        assert!(!drawn(cx, Role::Button, &format!("Discuss, {ROW}")));

        press(cx, Role::Button, &format!("Show {ROW}"));
        assert!(drawn(cx, Role::Group, "Lines 48 on"), "open, it shows its lines");
        assert!(drawn(cx, Role::Button, &format!("Agree, waive, {ROW}")));
        assert!(drawn(cx, Role::Button, "Show Empty invoice list writes a header alone"), "the other stays shut");

        press(cx, Role::Button, &format!("Hide {ROW}"));
        assert!(!drawn(cx, Role::Group, "Lines 48 on"), "a second press shuts it");
    }

    #[gpui::test]
    fn the_file_opens_the_pr_on_files_landed_on_the_findings_lines(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx);
        press(cx, Role::Link, "src/db/export.rs:48\u{2013}52");
        fresh(cx);
        assert!(drawn(cx, Role::Group, "Lines 48 to 52 of src/db/export.rs"), "the finding's lines are marked in the file");
        view.read_with(cx, |view, _| {
            let panel = view.pull_panel().expect("the PR is open");
            assert_eq!(panel.tab, super::super::pr_panel::PullTab::Files);
            assert_eq!(panel.current.as_deref(), Some("src/db/export.rs"));
            assert!(panel.land.as_ref().is_some_and(|land| !land.due.get()), "it scrolled to the lines once they were drawn");
        });
    }

    #[gpui::test]
    fn discuss_quotes_the_finding_into_the_box(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx);
        press(cx, Role::Button, &format!("Show {ROW}"));
        press(cx, Role::Button, &format!("Discuss, {ROW}"));
        let words = view.read_with(cx, |view, cx| view.composer.input.read(cx).value().to_string());
        assert!(words.starts_with("> About PR #212, SQL safety, src/db/export.rs:48\u{2013}52: Date filter built by string concatenation"), "{words:?}");
    }

    #[gpui::test]
    fn dismiss_takes_one_finding_off_the_card_and_leaves_the_other(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = on_screen(cx);
        press(cx, Role::Button, &format!("Show {ROW}"));
        press(cx, Role::Button, &format!("Dismiss, {ROW}"));
        assert!(drawn(cx, Role::Status, &format!("{ROW}, Dismissed")), "the finding reads dismissed");
        assert!(!drawn(cx, Role::Button, &format!("Agree, waive, {ROW}")), "its acts are gone");
        assert!(drawn(cx, Role::Button, "Show Empty invoice list writes a header alone"), "the other finding stands");
    }

    #[gpui::test]
    fn remove_takes_the_whole_review_off_needs_you(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = on_screen(cx);
        assert!(drawn(cx, Role::Button, &format!("Show {ROW}")), "the card stands");
        press(cx, Role::Button, "Remove");
        assert!(!drawn(cx, Role::Button, &format!("Show {ROW}")), "the card is gone");
        assert!(!drawn(cx, Role::Button, "Show Empty invoice list writes a header alone"), "with every finding on it");
    }

    #[test]
    fn a_finding_is_held_under_its_item_and_its_id() {
        let key = key_of("check_leftovers:armada#212", "sql-safety-1");
        assert_eq!(split_key(&key), Some(("check_leftovers:armada#212", "sql-safety-1")));
    }
}
