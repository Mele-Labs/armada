//! A block document's card in the thread: a header of its own, a live miniature of its first blocks cut with a fade, and a
//! slim footer. The header and the miniature are one press that opens the page.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use ipc::ArtifactForm;

use super::Place;
use crate::job_view::band_card::{ghost, most, shapes, state_chip, tile, Act, Do, Foot, Stand};
use crate::job_view::rows::tip;
use crate::job_view::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};

impl JobView {
    /// The header and the miniature of block document `page`'s card.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::job_view) fn blocks_card(&self, job: &str, page: &str, key: &str, title: &str, revision: u32, stand: Stand, words: Option<&str>, open: Do, look: &Look, cx: &Context<Self>) -> AnyElement {
        let drawn = self.block_pages.get(Place::Card, job, page);
        let held = drawn.as_ref().map(|page| page.read(cx));
        let kind = held.and_then(|page| page.kind());
        let when = held.and_then(|page| page.world.when.clone());
        let live = held.is_some_and(|page| page.world.live);
        let line: Vec<String> = kind.into_iter().chain(std::iter::once(format!("r{revision}"))).chain(when).collect();
        let dot = live.then(|| {
            labelled(
                div()
                    .id(SharedString::from(format!("blocks-card-live:{key}")))
                    .flex_none()
                    .size(look.length(token::SPACE_2))
                    .rounded_full()
                    .bg(look.color(token::STATUS_RUNNING))
                    .tooltip(tip("The Job is still at work on it")),
                Role::Status,
                "Live",
            )
        });
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .child(tile(look, ArtifactForm::Page))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id(SharedString::from(format!("band-title:{key}")))
                            .truncate()
                            .text_size(look.length(token::TEXT_BASE))
                            .line_height(look.length(token::LEADING_BASE))
                            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                            .text_color(look.color(token::FG_DEFAULT))
                            .tooltip(tip(title.to_string()))
                            .child(SharedString::from(title.to_string())),
                    )
                    .child(div().truncate().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(line.join(" \u{b7} ")))),
            )
            .children(dot)
            // The state stands only where it says more than that he is reading it.
            .children((stand != Stand::Reading).then(|| state_chip(look, format!("state:{key}"), stand, words, None)));
        let base = look.color(token::BG_BASE);
        let miniature = div()
            .id(SharedString::from(format!("blocks-card-page:{key}")))
            .relative()
            .h(most(look))
            .overflow_hidden()
            .flex()
            .bg(base)
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(match drawn {
                Some(page) => page.into_any_element(),
                None => div().p(look.length(token::SPACE_4)).w_full().child(shapes(look)).into_any_element(),
            })
            .child(div().absolute().left_0().right_0().bottom_0().h(look.length(token::SPACE_12)).bg(gpui::linear_gradient(180., gpui::linear_color_stop(base.opacity(0.), 0.), gpui::linear_color_stop(base, 1.))))
            // The miniature is a picture of the page: a press on it opens the page, nothing in it takes the mouse, and the wheel still turns the thread.
            .child(
                div()
                    .id(SharedString::from(format!("blocks-card-cover:{key}")))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .block_mouse_except_scroll()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        open(this, Act::Open, window, cx);
                    })),
            );
        div().flex().flex_col().child(head).child(labelled(miniature, Role::Image, format!("The first of {title}"))).into_any_element()
    }

    /// The card's slim footer: Archive and Open.
    pub(in crate::job_view) fn blocks_card_foot(&self, foot: &Foot, look: &Look, cx: &Context<Self>) -> AnyElement {
        let away = foot.archivable.then(|| ghost(look, foot, "archive", "Archive", "D", "Fold it away from your list", Act::Archive, cx));
        let open = foot.openable.then(|| ghost(look, foot, "open", "Open", "\u{21b5}", "Read it on its own", Act::Open, cx));
        div()
            .id(SharedString::from(format!("answers:{}", foot.key)))
            .flex()
            .items_center()
            .justify_end()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_2))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .children(away)
            .children(open)
            .into_any_element()
    }
}
