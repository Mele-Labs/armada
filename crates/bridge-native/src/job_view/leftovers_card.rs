//! The card in Needs you for one pull request whose fix round left something (`WaitingSource::CheckLeftovers`,
//! `ipc::CheckLeftovers`, `docs/concepts/pull-review.md`): its title, a line on what the Job fixed and whether the merge
//! is held, and each finding left with what he can do with it. A disputed finding shows the Job's reason with Agree,
//! waive and Disagree, send back; any other finding Waive…, which asks a line of reason, and Send back to Job. Runs held
//! at the cap show Let runs go on. A press settles the finding on the card at once; a refusal takes that back and says
//! Fleet's reason under it.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString, Window};
use ipc::{CheckLeftover, CheckLeftovers, FindingMark, NeedsYouRow, ReleaseCheckCap, RuleOnDispute, SendBackCheckFinding, WaiveCheckFinding, WaitingSource};

use super::acts::{button, refusal, Tone};
use super::dock::RowBoxFor;
use super::rows::{glyph, mono, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};

pub(super) const WAIVE: &str = "/review_checks/waive";
pub(super) const SEND_BACK: &str = "/review_checks/send_back";
pub(super) const DISPUTE: &str = "/review_checks/dispute";
pub(super) const RELEASE_CAP: &str = "/review_checks/release_cap";

/// What became of a finding on the card, until Fleet raises the card again without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Settled {
    Waived,
    SentBack,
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

impl JobView {
    /// The card an item holds, off the Job's record.
    fn leftovers_of<'a>(&self, id: &str, item: &str, cx: &'a gpui::App) -> Option<&'a CheckLeftovers> {
        self.record(id, cx)?.waiting_for.iter().find(|one| one.id == item && one.source == WaitingSource::CheckLeftovers)?.check_leftovers.as_ref()
    }

    /// Fleet's leftovers card drawn in Needs you, in place of a question's row. None where the item carries no card.
    pub(super) fn leftovers_in_needs(&self, id: &SharedString, row: &NeedsYouRow, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let card = self.leftovers_of(id, &row.id, cx)?;
        Some(self.leftovers_card(id, &row.id, card, look, cx))
    }

    fn leftovers_card(&self, id: &SharedString, item: &str, card: &CheckLeftovers, look: &Look, cx: &Context<Self>) -> AnyElement {
        let title = format!("PR #{} \u{b7} {}", card.number, card.title);
        let hue = look.color(if card.merge_held { token::STATUS_COMPLETED_FAILED } else { token::STATUS_AWAITING_REVIEW });
        let band = look.color(if card.merge_held { token::STATUS_COMPLETED_FAILED_BG } else { token::STATUS_AWAITING_REVIEW_BG });
        let state = if card.merge_held { "Merge held by a blocking finding" } else { "Left after the Job's fix round" };
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .bg(band)
            .child(div().id(SharedString::from(format!("leftovers-state:{item}"))).flex_none().child(glyph(look, "shield-alert", Size::Mark, hue)).tooltip(tip(state)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(title.clone())),
            );
        let said = round_said(card);
        let line = labelled(
            div().id(SharedString::from(format!("leftovers-round:{item}"))).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(said.clone())),
            Role::Status,
            said,
        );
        let cap = card.held_at_cap.then(|| self.leftovers_cap(id, item, card, look, cx));
        let findings: Vec<AnyElement> = card.findings.iter().map(|one| self.leftover(id, item, card, one, look, cx)).collect();
        labelled(
            div()
                .id(SharedString::from(format!("leftovers:{item}")))
                .w_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_RAISED))
                .shadow_sm()
                .child(head)
                .child(div().flex().flex_col().gap(look.length(token::SPACE_3)).px(look.length(token::SPACE_4)).pt(look.length(token::SPACE_3)).pb(look.length(token::SPACE_4)).child(line).children(cap).child(labelled(div().id(SharedString::from(format!("leftovers-list:{item}"))).flex().flex_col().children(findings), Role::List, "Findings left"))),
            Role::Region,
            title,
        )
        .into_any_element()
    }

    /// Runs held at the cap: the line that says so, and the press that lets them go on.
    fn leftovers_cap(&self, id: &SharedString, item: &str, card: &CheckLeftovers, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (job, item_at, repository, number) = (id.clone(), item.to_string(), card.repository.clone(), card.number);
        let released = self.dock_of(id).is_some_and(|dock| dock.leftovers_released.contains(item));
        let said_key = format!("leftovers-cap:{item}");
        let refused = self.dock_of(id).and_then(|dock| dock.said.get(&said_key).cloned());
        let words = if released { "Runs go on until the next push" } else { "Runs past this PR's cap wait for you" };
        let press = (!released).then(|| {
            labelled(
                button(look, SharedString::from(format!("leftovers-release:{item}")), "Let runs go on", Tone::Secondary, false, None, true)
                    .tab_index(0)
                    .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                    .tooltip(tip("Starts the runs held past this PR's cap. They go on until the next push"))
                    .on_click(cx.listener(move |this, _, window, cx| this.release_leftovers_cap(&job, &item_at, &repository, number, window, cx))),
                Role::Button,
                "Let runs go on",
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
            .child(div().flex_1().min_w(look.length(token::SPACE_12) * 4.).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(words))
            .children(press);
        let line = if released { labelled(line.id(SharedString::from(format!("leftovers-released:{item}"))), Role::Status, words).into_any_element() } else { line.into_any_element() };
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(line)
            .children(refused.map(|why| refusal(look, &said_key, why)))
            .into_any_element()
    }

    /// One finding: its dot, its tool and weight, its place, title and detail, the Job's dispute where it disputes it,
    /// and his acts on it.
    fn leftover(&self, id: &SharedString, item: &str, card: &CheckLeftovers, one: &CheckLeftover, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = key_of(item, &one.id);
        let weight = if one.blocking { "Blocking" } else { "Advisory" };
        let hue = look.color(if one.blocking { token::STATUS_COMPLETED_FAILED } else { token::STATUS_AWAITING_REVIEW });
        let dot = div()
            .id(SharedString::from(format!("leftover-dot:{key}")))
            .flex_none()
            .flex()
            .items_center()
            .h(look.length(token::LEADING_SM))
            .child(div().size(look.length(token::SPACE_2)).rounded_full().bg(hue))
            .tooltip(tip(if one.blocking { "Blocking: holds the merge while it is open" } else { "Advisory: does not hold the merge" }));
        let head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_SM))
            .child(div().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(format!("{} \u{b7} {weight}", one.tool))))
            .children(place_said(one).map(|place| div().font_family(mono(look)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(place))));
        let title = div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(one.title.clone()));
        let detail = (!one.detail.is_empty() && one.detail != one.title).then(|| div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(one.detail.clone())));
        let disputed = one.mark == FindingMark::Disputed;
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
        let settled = self.dock_of(id).and_then(|dock| dock.leftovers.get(&key).copied());
        let acts = match settled {
            Some(done) => {
                let said = match done {
                    Settled::Waived => "Waived",
                    Settled::SentBack => "Sent back to the Job",
                };
                labelled(
                    div()
                        .id(SharedString::from(format!("leftover-settled:{key}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_XS))
                        .text_color(look.color(token::FG_MUTED))
                        .child(glyph(look, if done == Settled::Waived { "circle-check" } else { "undo-2" }, Size::Small, look.color(token::FG_MUTED)))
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
        let waiving = self.row_box_under(id, &key, look, cx);
        let name = format!("{}, {} {weight}, {}", one.title, one.tool, place_said(one).unwrap_or_default());
        labelled(
            div()
                .id(SharedString::from(format!("leftover:{key}")))
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_2))
                .py(look.length(token::SPACE_3))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(dot)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_1))
                        .child(head)
                        .child(title)
                        .children(detail)
                        .children(dispute.map(|block| div().pt(look.length(token::SPACE_1)).child(block)))
                        .child(div().pt(look.length(token::SPACE_2)).child(acts))
                        .children(waiving)
                        .children(refused.map(|why| refusal(look, &said_key, why))),
                ),
            Role::ListItem,
            name.trim_end_matches(", ").to_string(),
        )
        .into_any_element()
    }

    /// A finding's two acts: on a dispute, Agree, waive and Disagree, send back; on any other, Waive… and Send back to Job.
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
                act("leftover-waive", "Waive\u{2026}", "Clears it with a line of reason kept with the PR", Tone::Secondary, Box::new(move |this, window, cx| this.open_row_box(&open, RowBoxFor::Waive, window, cx))),
                act("leftover-send-back", "Send back to Job", "Sends it back to the Job for one more round", Tone::Secondary, Box::new(move |this, window, cx| this.send_back_leftover(&j2, &i2, &r2, number, &f2, window, cx))),
            )
        };
        div().flex().flex_wrap().gap(look.length(token::SPACE_2)).child(first).child(second).into_any_element()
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
        CheckLeftovers { repository: "armada".into(), number: 212, title: "Add invoice export".into(), findings: Vec::new(), fixed, merge_held, held_at_cap: false }
    }

    #[test]
    fn the_round_line_says_what_the_job_fixed_and_whether_the_merge_is_held() {
        assert_eq!(round_said(&card(3, true)), "The Job fixed 3 findings. The merge is held.");
        assert_eq!(round_said(&card(1, false)), "The Job fixed 1 finding. The merge is not held.");
        assert_eq!(round_said(&card(0, true)), "The Job fixed none. The merge is held.");
    }

    #[test]
    fn a_finding_is_held_under_its_item_and_its_id() {
        let key = key_of("check_leftovers:armada#212", "sql-safety-1");
        assert_eq!(split_key(&key), Some(("check_leftovers:armada#212", "sql-safety-1")));
    }
}
