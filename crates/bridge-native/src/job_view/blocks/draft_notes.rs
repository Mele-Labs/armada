//! A draft's notes where the review sheet reads it: words he selects take Comment and Request change, as on a block
//! document. Either opens a box in the gutter level with the words; Enter keeps the note there, its line back to its
//! words, and Esc lets it go. The notes stay with the draft until Ask for changes sends them, each naming its block and
//! its words.

use gpui::{div, prelude::*, AnyElement, Context, Entity, FontWeight, Pixels, Role, SharedString, Subscription, Window};
use gpui_component::input::{Input, InputEvent, InputState};

use super::theme::Shape;
use super::{note_ink, BlockEvent, BlockPage};
use crate::labels::labelled;
use crate::look::token;

/// The note he is writing: on which words, whether it asks for a change, and where its box stands in the sheet.
pub(super) struct Writing {
    block: String,
    /// The key of the words he selected.
    on: Option<String>,
    quote: String,
    request: bool,
    top: Pixels,
    area: Entity<InputState>,
    _typed: Subscription,
}

/// What a note box's words are kept under while he writes, so a sheet shut and opened again finds them.
fn kept_key(page: &str) -> String {
    format!("draft-note:{page}")
}

impl BlockPage {
    /// Comment or Request change on the words he selected: the box opens beside them with the caret in it.
    pub(super) fn write_note(&mut self, block: String, quote: String, request: bool, window: &mut Window, cx: &mut Context<Self>) {
        let top = self.gutter.picked.map(|picked| picked.top()).unwrap_or_default();
        let key = kept_key(&self.page);
        let area = cx.new(|cx| InputState::new(window, cx).placeholder(if request { "What should change?" } else { "Comment" }));
        if let Some(kept) = crate::drafts::kept(&key, cx).filter(|kept| !kept.is_empty()) {
            area.update(cx, |area, cx| area.set_value(kept, window, cx));
        }
        let typed = cx.subscribe_in(&area, window, move |this: &mut BlockPage, area, event: &InputEvent, _, cx| match event {
            InputEvent::PressEnter { .. } => {
                this.keep_note(cx);
            }
            InputEvent::Change => crate::drafts::keep(&key, &area.read(cx).value(), cx),
            _ => {}
        });
        area.update(cx, |area, cx| area.focus(window, cx));
        self.writing = Some(Writing { block, on: self.selected_in.clone(), quote, request, top, area, _typed: typed });
        cx.notify();
    }

    /// Enter and ⌘↵: the note is kept beside its words, or let go where it holds no words. False where no box was open.
    pub(in crate::job_view) fn keep_note(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(writing) = self.writing.take() else { return false };
        let text = writing.area.read(cx).value().trim().to_string();
        crate::drafts::keep(&kept_key(&self.page), "", cx);
        if !text.is_empty() {
            cx.emit(BlockEvent::Noted { block: writing.block, quote: writing.quote, text, request: writing.request, on: writing.on });
        }
        cx.notify();
        true
    }

    /// Esc: the box shuts and its note is let go. False where no box was open.
    pub(in crate::job_view) fn drop_note(&mut self, cx: &mut Context<Self>) -> bool {
        if self.writing.take().is_none() {
            return false;
        }
        crate::drafts::keep(&kept_key(&self.page), "", cx);
        cx.notify();
        true
    }

    /// The caret is in the note box: every key is the box's.
    pub(in crate::job_view) fn writing_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        use gpui::Focusable as _;
        self.writing.as_ref().is_some_and(|writing| writing.area.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    /// The box in the gutter, level with the words it is on, its line back to them, in the note's hue.
    pub(super) fn writing_card(&self, shape: &Shape, gap: Pixels, floor: Pixels) -> Vec<AnyElement> {
        let Some(writing) = self.writing.as_ref() else { return Vec::new() };
        let look = &shape.look;
        let ink = note_ink(look, writing.request);
        let thick = look.length(token::BORDER_WIDTH) * 1.5;
        let enter = look.length(token::SPACE_4);
        // Under the notes already in the gutter where they reach past its words, a bent line back to them.
        let top = writing.top.max(floor);
        let (words, level) = (writing.top + enter, top + enter);
        let bar = |left: Pixels, top: Pixels, wide: Pixels, tall: Pixels| div().absolute().left(left).top(top).w(wide).h(tall).bg(ink).into_any_element();
        let mut drawn = if level == words {
            vec![bar(-gap, words, gap, thick)]
        } else {
            vec![bar(-gap, words, gap / 2., thick), bar(-gap / 2., words, thick, level - words + thick), bar(-gap / 2., level, gap / 2., thick)]
        };
        drawn.push(div().absolute().top(top).left_0().w_full().child(self.writing_box(shape)).into_any_element());
        drawn
    }

    /// The box under block `block` in a pane too narrow for the gutter, where the notes stand under their words.
    pub(super) fn writing_under(&self, block: &[String], shape: &Shape) -> Option<AnyElement> {
        self.writing.as_ref().filter(|writing| block.contains(&writing.block)).map(|_| self.writing_box(shape))
    }

    fn writing_box(&self, shape: &Shape) -> AnyElement {
        let Some(writing) = self.writing.as_ref() else { return div().into_any_element() };
        let look = &shape.look;
        let ink = note_ink(look, writing.request);
        let (said, name) = if writing.request { ("Change", "What should change?") } else { ("Comment", "Comment") };
        let rule = look.length(token::BORDER_WIDTH);
        div()
            .id(SharedString::from(format!("blocks-writing:{}", self.page)))
            .w_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(shape.corner())
            .bg(look.color(token::BG_RAISED))
            .border(rule)
            .border_color(ink)
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .child(div().text_size(look.length(token::TEXT_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(ink).child(said))
            .child(labelled(
                div().id(SharedString::from(format!("blocks-writing-box:{}", self.page))).key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_XS)).child(Input::new(&writing.area).appearance(false)),
                Role::TextInput,
                name,
            ))
            .into_any_element()
    }
}
