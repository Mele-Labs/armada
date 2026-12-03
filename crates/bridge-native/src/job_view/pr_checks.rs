//! The review tools a rule ran on the Job's pull request when it opened (`SessionRow::PrChecks`): one card a
//! set. A line for each finding, and at its right what became of it: fixed in a commit, or for the person.

use std::time::Duration;

use gpui::{div, prelude::*, Animation, AnimationExt, AnyElement, Context, FontWeight, KeyDownEvent, Role, SharedString, Window};
use ipc::{FindingMark, PrCheckFinding, PrCheckTool, PrCheckToolState, PrChecksState};

use super::pr_panel::PullTab;
use super::pulls::{pull_of, Pull, PullChecks, PullState};
use super::rows::{glyph, mono, tip, Size};
use super::{JobView, Page};
use crate::labels::labelled;
use crate::look::{token, Look};

/// The commit as the chip says it.
fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// What the chip at a finding's right says, and what its hover says.
fn mark_said(mark: &FindingMark) -> (String, String) {
    match mark {
        FindingMark::Fixed { commit } => (format!("Fixed \u{b7} {}", short(commit)), format!("Fixed in {commit}")),
        FindingMark::ForOwner => ("For you".into(), "The Job left this one for you".into()),
        FindingMark::Unmarked => ("For you".into(), "The Job has not said what it did with this one".into()),
        FindingMark::Disputed => ("For you".into(), "The Job disputes this one".into()),
        FindingMark::Waived { reason } => ("Waived".into(), format!("Waived: {reason}")),
        FindingMark::SentBack => ("Sent back".into(), "Sent back to the Job".into()),
    }
}

impl JobView {
    /// The pull request `number` as the panel opens it: the one the Job holds, else one made from the number alone.
    fn pull_numbered(&self, job: &str, number: u64, cx: &gpui::App) -> Pull {
        let held = self.record(job, cx).and_then(|record| record.attachments.iter().find_map(|one| pull_of(record, one, None).filter(|pull| pull.number == number)));
        held.unwrap_or_else(|| Pull {
            number,
            title: String::new(),
            branch: String::new(),
            address: String::new(),
            state: PullState::Open,
            checks: PullChecks::Running,
            failing: String::new(),
            auto: false,
            queued: false,
            job: job.to_string(),
            manifest: self.record(job, cx).and_then(|record| record.manifest_id.as_ref().map(|id| id.as_str().to_string())),
            from: None,
            base: None,
            root_base: None,
            stacked_on: None,
            merge: ipc::PullRequestMergeState::Unknown,
        })
    }

    /// Open the pull request's panel on its Review tab.
    fn open_pr_checks_panel(&mut self, number: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let pull = self.pull_numbered(&job, number, cx);
        self.open_pull(pull, window, cx);
        self.pull_tab(PullTab::Review, window, cx);
    }

    /// One finding: its words, and in a column of its own the chip that says what became of it.
    fn pr_check_finding(&self, one: &PrCheckFinding, look: &Look) -> AnyElement {
        let (said, hover) = mark_said(&one.mark);
        let fixed = matches!(one.mark, FindingMark::Fixed { .. });
        let (ink, fill) = if fixed { (look.color(token::FG_MUTED), look.color(token::BG_SUNKEN)) } else { (look.color(token::ACCENT), look.color(token::ACCENT_MUTED)) };
        let chip = div()
            .id(SharedString::from(format!("pr-check-mark:{}", one.id)))
            .flex_none()
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_SM))
            .bg(fill)
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(ink)
            .when(fixed, |chip| chip.font_family(mono(look)))
            .tooltip(tip(hover))
            .child(SharedString::from(said.clone()));
        labelled(
            div()
                .id(SharedString::from(format!("pr-check-finding:{}", one.id)))
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_3))
                .child(div().flex_1().min_w_0().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(one.text.clone())))
                .child(div().flex_none().w(look.length(token::SPACE_12) * 2.5).flex().justify_end().child(chip)),
            Role::ListItem,
            format!("{}, {said}", one.text),
        )
        .into_any_element()
    }

    /// A tool's name over its findings: a loading glyph while it reads, a failed one with Fleet's reason where it failed.
    fn pr_check_tool(&self, id: &str, tool: &PrCheckTool, look: &Look) -> AnyElement {
        let mark = match tool.state {
            PrCheckToolState::Running => Some(
                div()
                    .id(SharedString::from(format!("pr-check-state:{id}:{}", tool.id)))
                    .child(glyph(look, "loader-circle", Size::Small, look.color(token::STATUS_RUNNING)).with_animation(
                        SharedString::from(format!("pr-check-loading:{id}:{}", tool.id)),
                        Animation::new(Duration::from_secs(1)).repeat(),
                        |glyph, time| glyph.with_transformation(gpui::Transformation::rotate(gpui::percentage(time))),
                    ))
                    .tooltip(tip("Reading the pull request")),
            ),
            PrCheckToolState::Failed => Some(
                div()
                    .id(SharedString::from(format!("pr-check-state:{id}:{}", tool.id)))
                    .child(glyph(look, "circle-x", Size::Small, look.color(token::RUN_FAILED)))
                    .tooltip(tip(tool.failed.clone().unwrap_or_else(|| "It ended with no answer".into()))),
            ),
            PrCheckToolState::Done => None,
        };
        let failed = tool.state == PrCheckToolState::Failed;
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(look.color(if failed { token::RUN_FAILED } else { token::FG_MUTED }))
            .children(mark)
            .child(SharedString::from(tool.name.clone()));
        let name = match tool.state {
            PrCheckToolState::Running => format!("{}, running", tool.name),
            PrCheckToolState::Failed => format!("{}, failed", tool.name),
            PrCheckToolState::Done => tool.name.clone(),
        };
        labelled(
            div()
                .id(SharedString::from(format!("pr-check-tool:{id}:{}", tool.id)))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .child(head)
                .children(tool.findings.iter().map(|one| self.pr_check_finding(one, look))),
            Role::Group,
            name,
        )
        .into_any_element()
    }

    /// The set's card: its head, each tool with its findings, and a link to the pull request's Review tab.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pr_checks(&self, id: &str, number: u64, head: &str, state: PrChecksState, tools: &[PrCheckTool], page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let said = if state == PrChecksState::Running { "PR checks running" } else { "PR checks finished" };
        let spot = self.spot(page, &format!("pr-checks:{id}"), cx);
        let open = cx.listener(move |this, _, window, cx| this.open_pr_checks_panel(number, window, cx));
        let press = cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                cx.stop_propagation();
                this.open_pr_checks_panel(number, window, cx);
            }
        });
        let top = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_SM))
            .child(glyph(look, "shield-check", Size::Mark, look.color(if state == PrChecksState::Running { token::STATUS_RUNNING } else { token::STEP_ADVANCED })))
            .child(div().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child(said))
            .child(div().font_family(mono(look)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(format!("#{number} \u{b7} {}", short(head)))));
        let link = labelled(
            div()
                .id(SharedString::from(format!("pr-checks-open:{id}")))
                .track_focus(&spot.focus)
                .rounded(look.length(token::RADIUS_SM))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::ACCENT))
                .cursor_pointer()
                .hover(|link| link.bg(look.color(token::ACCENT_FAINT)))
                .focus_visible(|link| link.border_color(look.color(token::ACCENT)))
                .on_key_down(press)
                .on_click(open)
                .child("Open in the PR panel"),
            Role::Link,
            "Open in the PR panel",
        );
        labelled(
            Self::padded(look, div())
                .id(SharedString::from(format!("pr-checks:{id}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_RAISED))
                .child(top)
                .children(tools.iter().map(|tool| self.pr_check_tool(id, tool, look)))
                .child(div().flex().child(link)),
            Role::Region,
            said,
        )
        .into_any_element()
    }
}
