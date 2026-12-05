//! Blocks of words: prose, a heading, a callout, a quote and code.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use gpui_component::text::TextView;
use ipc::blocks::{ProseSize, Tone};

use super::find::piece;
use super::layout::{group, said_of};
use super::theme::{hue, Shape};
use super::{BlockEvent, BlockPage};
use crate::job_view::rows::{glyph, tip, Size};
use crate::job_view::sketch_card::mixed;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

impl BlockPage {
    /// The words of a text view in the document's type, selectable, a link to `#id` scrolling to that block.
    pub(super) fn words(&self, key: &str, size: Token, ink: Token, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        // The draft he edits draws its own words, in the view's type.
        if let Some(live) = self.live_piece(key, look, self.marks_of(key, usize::MAX, look), gpui::Point::default()) {
            let words = div().w_full().text_size(look.length(size)).line_height(gpui::relative(1.6)).text_color(look.color(ink)).child(live);
            return match shape.body_font() {
                Some(family) => words.font_family(family).into_any_element(),
                None => words.into_any_element(),
            };
        }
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
            // The view sets its lines at 1.6 times its type.
            cell.set((cell.get().0, look.length(size), look.length(size) * 1.6));
            gpui::canvas(move |bounds, _, _| cell.set((bounds, cell.get().1, cell.get().2)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
        });
        let words = div().relative().w_full().child(view).children(probe);
        match shape.body_font() {
            Some(family) => words.font_family(family).into_any_element(),
            None => words.into_any_element(),
        }
    }

    /// The words kept under `key` as VoiceOver reads them: a view's, or the draft's he edits.
    fn said_of(&self, key: &str, cx: &Context<Self>) -> Option<String> {
        self.texts.get(key).map(|state| said_of(state.read(cx).rendered_text().as_str())).or_else(|| self.live_words(key, cx).map(|words| said_of(&words)))
    }

    /// A link pressed: `#id` goes to that block, anything else to the Job view.
    pub(super) fn follow(&mut self, address: &str, cx: &mut Context<Self>) {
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
        let said = self.said_of(id, cx).unwrap_or_default();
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
            .child(self.marked(&piece(id, "h"), words, look));
        let head = match shape.display_font() {
            Some(family) => head.font_family(family),
            None => head,
        };
        labelled(head, Role::Heading, words.to_string()).into_any_element()
    }

    /// Items one under another, each its own words: an accent dot, or the item's number, in a column beside them.
    pub(super) fn list(&self, id: &str, items: &[String], ordered: bool, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let line = look.length(token::TEXT_BASE) * 1.6;
        let rows = items.iter().enumerate().map(|(at, item)| {
            let mark = if ordered {
                div()
                    .text_size(look.length(token::TEXT_BASE))
                    .line_height(line)
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::ACCENT))
                    .child(SharedString::from(format!("{}.", at + 1)))
                    .into_any_element()
            } else {
                div().h(line).flex().items_center().child(div().size(look.length(token::SPACE_1) * 1.5).rounded_full().bg(look.color(token::ACCENT))).into_any_element()
            };
            div()
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_2))
                .child(div().flex_none().w(look.length(if ordered { token::SPACE_6 } else { token::SPACE_3 })).flex().justify_end().child(mark))
                .child(div().flex_1().min_w_0().child({
                    let key = format!("{id}/{at}");
                    let said = self.said_of(&key, cx).unwrap_or_else(|| said_of(item));
                    group(format!("blocks-item:{key}"), said, self.words(&key, token::TEXT_BASE, token::FG_MUTED, shape, cx))
                }))
        });
        let said = items.first().map(|first| said_of(first.as_str())).unwrap_or_default();
        labelled(
            div().id(SharedString::from(format!("blocks-list:{id}"))).w_full().flex().flex_col().gap(look.length(token::SPACE_1)).children(rows),
            Role::List,
            format!("List: {said}"),
        )
        .into_any_element()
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
        let said = title.map(str::to_string).unwrap_or_else(|| self.said_of(id, cx).unwrap_or_default());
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
                                .child(self.marked(&piece(id, "t"), title, look))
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
        let said = self.said_of(id, cx).unwrap_or_default();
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
                        .children(cite.map(|cite| div().not_italic().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(self.marked(&piece(id, "cite"), cite, look)))),
                ),
        )
    }

    /// Code in the mono face on a sunken ground: its language, then Run where the Job offers the command to run, and
    /// Copy, along its top. A run's screen stands under it, as under a thread's run.
    pub(super) fn code(&self, id: &str, text: &str, lang: Option<&str>, run: bool, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let copied = self.copied.as_deref() == Some(id);
        let copy = {
            let (said, glyph_name, ink) = if copied { ("Copied", "check", look.color(token::STATUS_COMPLETED_SUCCESS)) } else { ("Copy", "copy", look.color(token::FG_SUBTLE)) };
            let words = text.to_string();
            let key = id.to_string();
            labelled(
                code_press(look, format!("blocks-copy:{id}"), ink)
                    .tooltip(tip(if copied { "Copied to the clipboard" } else { "Copy the code" }))
                    .on_click(cx.listener(move |this, _, window, cx| this.copy_code(&key, &words, window, cx)))
                    .child(glyph(look, glyph_name, Size::Small, ink))
                    .child(said),
                Role::Button,
                said,
            )
        };
        let command = text.trim().to_string();
        let ran = self.world.runs.get(&command).cloned();
        let run = run.then(|| {
            let (glyph_name, said, ink) = match &ran {
                Some((glyph_name, words)) => (*glyph_name, words.clone(), look.color(token::FG_MUTED)),
                None => ("play", SharedString::from("Run"), look.color(token::FG_SUBTLE)),
            };
            let running = ran.is_some();
            labelled(
                code_press(look, format!("blocks-run:{id}"), ink)
                    .tooltip(tip("Run it on your Mac"))
                    .when(!running, |press| press.on_click(cx.listener({
                        let command = command.clone();
                        move |_, _, _, cx| cx.emit(BlockEvent::Run(command.clone()))
                    })))
                    .child(glyph(look, glyph_name, Size::Small, ink))
                    .child(said.clone()),
                Role::Button,
                if running { said } else { SharedString::from("Run") },
            )
        });
        let top = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .pl(look.length(token::SPACE_4))
            .pr(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(div().flex_1().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).children(lang.map(|lang| SharedString::from(lang.to_string()))))
            .children(run)
            .child(copy);
        let screen = crate::terminal::run::under_item(&self.job, &command, cx).map(|pane| div().w_full().border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)).child(pane));
        labelled(
            div()
                .id(SharedString::from(format!("blocks-code:{id}")))
                .w_full()
                .flex()
                .flex_col()
                .rounded(shape.corner())
                .overflow_hidden()
                .bg(look.color(token::BG_SUNKEN))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(top)
                .child(
                    div()
                        .px(look.length(token::SPACE_4))
                        .py(look.length(token::SPACE_3))
                        .font_family(crate::job_view::rows::mono(look))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_SM))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(self.marked(&piece(id, "code"), text, look)),
                )
                .children(screen),
            Role::Group,
            format!("Code: {}", said_of(text)),
        )
        .into_any_element()
    }

    /// The code's words go to the clipboard, and its Copy reads Copied for a moment.
    fn copy_code(&mut self, key: &str, words: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(words.to_string()));
        self.copied = Some(key.to_string());
        self._copied = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _ = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

/// How long Copy reads Copied.
const COPIED_FOR: std::time::Duration = std::time::Duration::from_secs(2);

/// A quiet press along a code block's top: a glyph and a word.
fn code_press(look: &Look, id: String, ink: gpui::Hsla) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_CONTROL_SM))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .text_size(look.length(token::TEXT_XS))
        .text_color(ink)
        .cursor_pointer()
        .hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
}

/// A look's colour for a tone, for a part that draws in it.
#[allow(dead_code)]
pub(super) fn tone_ink(look: &Look, tone: Tone) -> gpui::Hsla {
    look.color(hue(tone))
}
