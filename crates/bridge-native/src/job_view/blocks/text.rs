//! Blocks of words: prose, a heading, a callout, a quote and code.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use gpui_component::text::TextView;
use ipc::blocks::{ProseSize, Tone};

use super::layout::{group, said_of};
use super::theme::{hue, Shape};
use super::{BlockEvent, BlockPage};
use crate::job_view::rows::{glyph, Size};
use crate::job_view::sketch_card::mixed;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

impl BlockPage {
    /// The words of a text view in the document's type, selectable, a link to `#id` scrolling to that block.
    pub(super) fn words(&self, key: &str, size: Token, ink: Token, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let Some(state) = self.texts.get(key) else { return div().into_any_element() };
        let me = cx.weak_entity();
        let view = TextView::new(state)
            .w_full()
            .text_size(look.length(size))
            .line_height(gpui::relative(1.6))
            .text_color(look.color(ink))
            .selectable(true)
            .on_link_click(move |address, _, _, cx| {
                let address = address.to_string();
                me.update(cx, |this, cx| this.follow(&address, cx)).ok();
            });
        // Its bounds and type, so a note finds the line its words are on.
        let probe = self.gutter.words.get(key).cloned().map(|cell| {
            cell.set((cell.get().0, look.length(size)));
            gpui::canvas(move |bounds, _, _| cell.set((bounds, cell.get().1)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
        });
        let words = div().relative().w_full().child(view).children(probe);
        match shape.body_font() {
            Some(family) => words.font_family(family).into_any_element(),
            None => words.into_any_element(),
        }
    }

    /// A link pressed: `#id` goes to that block, anything else to the Job view.
    fn follow(&mut self, address: &str, cx: &mut Context<Self>) {
        match address.strip_prefix('#') {
            Some(block) => self.go_to(block, cx),
            None => cx.emit(BlockEvent::Link(address.to_string())),
        }
    }

    pub(super) fn prose(&self, id: &str, size: ProseSize, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let (text, ink) = match size {
            ProseSize::Lead => (token::TEXT_LG, token::FG_MUTED),
            ProseSize::Body => (token::TEXT_BASE, token::FG_MUTED),
            ProseSize::Small => (token::TEXT_SM, token::FG_SUBTLE),
        };
        let said = self.texts.get(id).map(|state| said_of(state.read(cx).rendered_text().as_str())).unwrap_or_default();
        group(format!("blocks-prose:{id}"), if said.is_empty() { "Words".to_string() } else { said }, self.words(id, text, ink, shape, cx))
    }

    pub(super) fn heading(&self, id: &str, words: &str, level: u8, shape: &Rc<Shape>) -> AnyElement {
        let look = &shape.look;
        let (size, line, ink) = match level {
            1 => (token::TEXT_2XL, token::LEADING_2XL, token::FG_DEFAULT),
            2 => (token::TEXT_XL, token::LEADING_XL, token::FG_DEFAULT),
            3 => (token::TEXT_BASE, token::LEADING_BASE, token::FG_DEFAULT),
            _ => (token::TEXT_SM, token::LEADING_SM, token::FG_MUTED),
        };
        let head = div()
            .id(SharedString::from(format!("blocks-heading:{id}")))
            .w_full()
            .text_size(look.length(size))
            .line_height(look.length(line))
            .font_weight(FontWeight(look.number(if level <= 3 { token::WEIGHT_HEADING } else { token::WEIGHT_MEDIUM })))
            .text_color(look.color(ink))
            .child(SharedString::from(words.to_string()));
        let head = match shape.display_font() {
            Some(family) => head.font_family(family),
            None => head,
        };
        labelled(head, Role::Heading, words.to_string()).into_any_element()
    }

    /// Words set apart in their tone: a tint of it with a hairline all round in it, its glyph, the title in its hue.
    pub(super) fn callout(&self, id: &str, title: Option<&str>, tone: Option<Tone>, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let tone = tone.unwrap_or(Tone::Info);
        let ink = hue(tone);
        let mark = match tone {
            Tone::Success => "circle-check",
            Tone::Caution => "triangle-alert",
            Tone::Danger => "octagon-alert",
            Tone::Neutral | Tone::Accent | Tone::Info => "info",
        };
        let said = title.map(str::to_string).unwrap_or_else(|| self.texts.get(id).map(|state| said_of(state.read(cx).rendered_text().as_str())).unwrap_or_default());
        labelled(
            div()
                .id(SharedString::from(format!("blocks-callout:{id}")))
                .w_full()
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_3))
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_3))
                .rounded(shape.corner())
                .bg(mixed(look, ink, 0.1))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(ink).opacity(0.35))
                .child(div().pt(look.length(token::SPACE_1)).child(glyph(look, mark, Size::Mark, look.color(ink))))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_1))
                        .children(title.map(|title| {
                            div()
                                .text_size(look.length(token::TEXT_SM))
                                .line_height(look.length(token::LEADING_SM))
                                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                                .text_color(look.color(ink))
                                .child(SharedString::from(title.to_string()))
                        }))
                        .child(self.words(id, token::TEXT_SM, token::FG_DEFAULT, shape, cx)),
                ),
            Role::Note,
            said,
        )
        .into_any_element()
    }

    /// Words quoted: set larger under a quote glyph, whom they are from under them.
    pub(super) fn quote(&self, id: &str, cite: Option<&str>, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let said = self.texts.get(id).map(|state| said_of(state.read(cx).rendered_text().as_str())).unwrap_or_default();
        group(
            format!("blocks-quote:{id}"),
            format!("Quote: {said}"),
            div()
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .child(div().pt(look.length(token::SPACE_1)).child(glyph(look, "quote", Size::Mark, look.color(token::FG_SUBTLE))))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_2))
                        .italic()
                        .child(self.words(id, token::TEXT_LG, token::FG_DEFAULT, shape, cx))
                        .children(cite.map(|cite| div().not_italic().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(cite.to_string())))),
                ),
        )
    }

    /// Code in the mono face on a sunken ground, its language at the top right.
    pub(super) fn code(&self, id: &str, text: &str, lang: Option<&str>, shape: &Rc<Shape>) -> AnyElement {
        let look = &shape.look;
        labelled(
            div()
                .id(SharedString::from(format!("blocks-code:{id}")))
                .relative()
                .w_full()
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_3))
                .rounded(shape.corner())
                .bg(look.color(token::BG_SUNKEN))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .font_family(crate::job_view::rows::mono(look))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .children(lang.map(|lang| {
                    div()
                        .absolute()
                        .top(look.length(token::SPACE_2))
                        .right(look.length(token::SPACE_3))
                        .text_size(look.length(token::TEXT_2XS))
                        .text_color(look.color(token::FG_SUBTLE))
                        .child(SharedString::from(lang.to_string()))
                }))
                .child(SharedString::from(text.to_string())),
            Role::Group,
            format!("Code: {}", said_of(text)),
        )
        .into_any_element()
    }
}

/// A look's colour for a tone, for a part that draws in it.
#[allow(dead_code)]
pub(super) fn tone_ink(look: &Look, tone: Tone) -> gpui::Hsla {
    look.color(hue(tone))
}
