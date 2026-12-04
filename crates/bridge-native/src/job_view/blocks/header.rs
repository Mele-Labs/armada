//! The page's head: the title, then one quiet line (kind, project, revision, day, and Live while the Job writes it), and
//! what changed as one line, `3 changes since revision 3`, with **Show** at its right unfolding the Job's lines.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use ipc::blocks::BlockDocument;

use super::buttons::{button, Press};
use super::BlockPage;
use crate::job_view::rows::tip;
use crate::labels::labelled;
use super::theme::Shape;
use crate::look::token;

/// A word with its first letter raised.
fn raised(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl BlockPage {
    pub(super) fn header(&self, document: &BlockDocument, shape: &Shape, _cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let dot = |ink| div().flex_none().size(look.length(token::SPACE_2) - look.length(token::BORDER_WIDTH) * 2.).rounded_full().bg(ink);
        let mut quiet: Vec<String> = Vec::new();
        if !document.kind.trim().is_empty() {
            quiet.push(raised(document.kind.trim()));
        }
        quiet.extend(self.world.project.clone());
        quiet.push(format!("Revision {}", self.revision));
        quiet.extend(self.world.when.clone());
        let said = quiet.join(" \u{b7} ");
        let live = self.world.live.then(|| {
            let ink = look.color(token::STATUS_COMPLETED_SUCCESS);
            div()
                .id(SharedString::from(format!("blocks-live:{}", self.page)))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .text_color(ink)
                .tooltip(tip("The Job is still writing it: what it changes comes in as it writes"))
                .child("\u{b7}")
                .child(dot(ink))
                .child("Live")
        });
        let line = labelled(
            div()
                .id(SharedString::from(format!("blocks-quiet:{}", self.page)))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(look.length(token::SPACE_1) + look.length(token::BORDER_WIDTH))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(look.color(token::FG_SUBTLE))
                .child(SharedString::from(said.clone()))
                .children(live),
            Role::Label,
            if self.world.live { format!("{said} \u{b7} Live") } else { said },
        );
        let title = div()
            .id(SharedString::from(format!("blocks-title:{}", self.page)))
            .w_full()
            .text_size(look.length(token::TEXT_2XL) * 1.3)
            .line_height(look.length(token::LEADING_2XL) * 1.2)
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(look.color(token::FG_DEFAULT))
            .child(self.marked(super::find::TITLE, &document.title, look));
        let title = match shape.display_font() {
            Some(family) => title.font_family(family),
            None => title,
        };
        div().flex().flex_col().gap(look.length(token::SPACE_2)).child(labelled(title, Role::Heading, document.title.clone())).child(line).into_any_element()
    }

    /// What this revision changed: one line between hairlines, its lines unfolded under it on Show. None on a first
    /// revision, or where the Job named no change.
    pub(super) fn changes(&self, document: &BlockDocument, shape: &Shape, cx: &Context<Self>) -> Option<AnyElement> {
        if document.changes.is_empty() || self.revision < 2 {
            return None;
        }
        let look = &shape.look;
        let count = document.changes.len();
        let said = format!("{count} {} since revision {}", if count == 1 { "change" } else { "changes" }, self.revision - 1);
        let open = self.show_changes;
        let label: &'static str = if open { "Hide" } else { "Show" };
        let toggle = labelled(
            button(look, shape, format!("blocks-show-changes:{}", self.page), label, Press::Quiet, true)
                .text_color(look.color(token::ACCENT))
                .tooltip(tip(if open { "Fold what changed away" } else { "What this revision changed" }))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_changes = !this.show_changes;
                    cx.notify();
                })),
            Role::Button,
            if open { "Hide what changed" } else { "Show what changed" },
        );
        let list = open.then(|| {
            labelled(
                div()
                    .id(SharedString::from(format!("blocks-changes:{}", self.page)))
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1))
                    .pl(look.length(token::SPACE_4))
                    .pb(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .children(document.changes.iter().map(|line| {
                        div()
                            .flex()
                            .items_start()
                            .gap(look.length(token::SPACE_2))
                            .child(div().mt(look.length(token::SPACE_2)).flex_none().size(look.length(token::SPACE_1)).rounded_full().bg(look.color(token::FG_SUBTLE)))
                            .child(SharedString::from(line.clone()))
                    })),
                Role::List,
                "What changed",
            )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .border_t(look.length(token::BORDER_WIDTH))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .py(look.length(token::SPACE_1))
                        .text_size(look.length(token::TEXT_SM))
                        .text_color(look.color(token::FG_MUTED))
                        .child(div().flex_none().size(look.length(token::SPACE_2) - look.length(token::BORDER_WIDTH) * 2.).rounded_full().bg(look.color(token::STATUS_RUNNING)))
                        .child(labelled(div().id(SharedString::from(format!("blocks-changed:{}", self.page))).flex_1().min_w_0().child(SharedString::from(said.clone())), Role::Label, said))
                        .child(toggle),
                )
                .children(list)
                .into_any_element(),
        )
    }
}
