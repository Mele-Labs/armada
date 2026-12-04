//! The contents: Search at the top, then every level-2 heading, each a press to its section, the section the words are
//! at marked. A rail at the left where there is room, else a strip of the same entries above the words.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use gpui_component::input::Input;

use super::BlockPage;
use crate::job_view::rows::{glyph, tip, Size};
use crate::labels::labelled;
use crate::look::{token, Look};

impl BlockPage {
    /// The search box: Return goes to the next block that holds what was typed.
    fn search_box(&self, look: &Look) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .h(look.length(token::H_CONTROL))
            .px(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG))
            .bg(look.color(token::BG_RAISED))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(glyph(look, "search", Size::Small, look.color(token::FG_SUBTLE)))
            .child(labelled(
                div()
                    .id(SharedString::from(format!("blocks-search:{}", self.page)))
                    .key_context(crate::keymap::TEXT_BOX)
                    .flex_1()
                    .min_w_0()
                    .text_size(look.length(token::TEXT_SM))
                    .child(Input::new(&self.search).appearance(false)),
                Role::SearchInput,
                "Search the document",
            ))
            .into_any_element()
    }

    /// One entry: a press goes to its section.
    fn entry(&self, id: &str, words: &str, on: bool, look: &Look, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        let block = id.to_string();
        div()
            .id(SharedString::from(format!("blocks-entry:{}:{id}", self.page)))
            .flex()
            .items_center()
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_1) + look.length(token::BORDER_WIDTH))
            .rounded(look.length(token::RADIUS_LG))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .cursor_pointer()
            .when(on, |entry| entry.bg(look.color(token::BG_RAISED)).text_color(look.color(token::FG_DEFAULT)))
            .when(!on, |entry| entry.text_color(look.color(token::FG_MUTED)).hover(|style| style.bg(look.color(token::BG_RAISED)).text_color(look.color(token::FG_DEFAULT))))
            .on_click(cx.listener(move |this, _, _, cx| this.go_to(&block, cx)))
            .child(div().min_w_0().truncate().child(SharedString::from(words.to_string())))
    }

    /// The rail at the left: Search, then the headings.
    pub(super) fn rail(&self, look: &Look, cx: &Context<Self>) -> AnyElement {
        let heads = self.heads();
        let on = self.on_head(&heads, look);
        let entries = heads.iter().map(|(id, words)| labelled(self.entry(id, words, on.as_deref() == Some(id.as_str()), look, cx).tooltip(tip(format!("Go to {words}"))), Role::Button, format!("Go to {words}")));
        labelled(
            div()
                .id(SharedString::from(format!("blocks-rail:{}", self.page)))
                .flex_none()
                .w(look.length(token::SPACE_12) * 4.)
                .h_full()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .pl(look.length(token::SPACE_8))
                .pt(look.length(token::SPACE_8))
                .overflow_y_scroll()
                .child(div().pb(look.length(token::SPACE_6)).child(self.search_box(look)))
                .children((!heads.is_empty()).then(|| {
                    div()
                        .px(look.length(token::SPACE_3))
                        .pb(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_XS))
                        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                        .text_color(look.color(token::FG_SUBTLE))
                        .child("Contents")
                }))
                .children(entries),
            Role::Region,
            "Contents",
        )
        .into_any_element()
    }

    /// The contents in a narrow pane: Search and the headings in one strip above the words.
    pub(super) fn strip(&self, look: &Look, cx: &Context<Self>) -> AnyElement {
        let heads = self.heads();
        let on = self.on_head(&heads, look);
        let entries = heads.iter().map(|(id, words)| labelled(self.entry(id, words, on.as_deref() == Some(id.as_str()), look, cx).flex_none().whitespace_nowrap(), Role::Button, format!("Go to {words}")));
        labelled(
            div()
                .id(SharedString::from(format!("blocks-strip:{}", self.page)))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_2))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .overflow_x_scroll()
                .child(div().flex_none().w(look.length(token::SPACE_12) * 3.).child(self.search_box(look)))
                .children(entries),
            Role::Region,
            "Contents",
        )
        .into_any_element()
    }
}
