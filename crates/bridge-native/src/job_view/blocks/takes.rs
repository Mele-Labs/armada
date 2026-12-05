//! Takes put to him: a tile each in a row, a radio dot at its corner, the Job's pick first and chosen until he
//! chooses another. **Send pick** casts it (`cast_page_vote`, the block's id as the vote), and a quiet **Ask for changes**
//! opens a comment on the question. Once cast, the tile he picked stays marked.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use ipc::blocks::Take;

use super::find::piece;
use super::buttons::{button, Press};
use super::theme::Shape;
use super::{BlockEvent, BlockPage, Room};
use crate::job_view::rows::{glyph, tip, Size};
use crate::job_view::sketch_card::mixed;
use crate::labels::labelled;
use crate::look::token;

impl BlockPage {
    /// The take chosen on block `block`: his, else the one he cast, else the Job's pick.
    fn chosen(&self, block: &str, takes: &[Take]) -> Option<String> {
        self.picks.get(block).or_else(|| self.cast_of(block)).cloned().or_else(|| takes.first().map(|take| take.id.clone()))
    }

    /// The pick cast on block `block`, from here or as Fleet lists it.
    fn cast_of(&self, block: &str) -> Option<&String> {
        self.sent.get(block).or_else(|| self.world.votes.get(block))
    }

    pub(super) fn takes(&self, id: &str, question: &str, takes: &[Take], shape: &Rc<Shape>, room: Room, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let chosen = self.chosen(id, takes);
        let cast = self.cast_of(id).cloned();
        let sending = self.sending.as_deref() == Some(id);
        let tiles = takes.iter().enumerate().map(|(at, take)| {
            let on = chosen.as_deref() == Some(take.id.as_str());
            let theirs = at == 0;
            let accent = look.color(token::ACCENT);
            let dot = div()
                .flex_none()
                .size(look.length(token::SPACE_4) + look.length(token::BORDER_WIDTH) * 2.)
                .rounded_full()
                .border(look.length(token::BORDER_WIDTH) * 1.5)
                .border_color(if on { accent } else { look.color(token::BORDER_STRONG) })
                .when(on, |dot| dot.bg(accent));
            let (block, take_id) = (id.to_string(), take.id.clone());
            let named = if theirs { format!("{}, the Job's pick", take.title) } else { take.title.clone() };
            labelled(
                div()
                    .id(SharedString::from(format!("blocks-take:{id}:{}", take.id)))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_2))
                    .p(look.length(token::SPACE_4))
                    .rounded(shape.corner())
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(if on { accent } else { look.color(token::BORDER_SUBTLE) })
                    .bg(if on { mixed(look, token::ACCENT, 0.07) } else { look.color(token::BG_RAISED) })
                    .cursor_pointer()
                    .when(!on, |tile| tile.hover(|style| style.border_color(look.color(token::BORDER_DEFAULT))))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        // A drag that selected the take's words is no pick.
                        if gpui_base::TextSelection::has_selection(window, cx) {
                            return;
                        }
                        this.picks.insert(block.clone(), take_id.clone());
                        this.said = None;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(look.length(token::SPACE_2))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(look.length(token::TEXT_SM))
                                    .line_height(look.length(token::LEADING_SM))
                                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                                    .text_color(look.color(token::FG_DEFAULT))
                                    .child(self.marked(&piece(&format!("{id}/{}", take.id), "t"), &take.title, look)),
                            )
                            .child(dot),
                    )
                    .children(take.text.as_ref().map(|_| self.words(&format!("{id}/{}", take.id), token::TEXT_XS, token::FG_SUBTLE, shape, cx)))
                    .children(theirs.then(|| {
                        div()
                            .id(SharedString::from(format!("blocks-take-theirs:{id}")))
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_1))
                            .text_size(look.length(token::TEXT_2XS))
                            .text_color(look.color(token::FG_SUBTLE))
                            .tooltip(tip("The take the Job would choose"))
                            .child(glyph(look, "sparkles", Size::Small, look.color(token::FG_SUBTLE)))
                            .child("Job's pick")
                    })),
                Role::RadioButton,
                named,
            )
        });
        let row = if room == Room::Narrow { div().flex().flex_col() } else { div().flex().items_stretch() };
        let fresh = chosen.is_some() && chosen != cast && !sending;
        let (block, take) = (id.to_string(), chosen.clone().unwrap_or_default());
        let send = button(look, shape, format!("blocks-send-pick:{id}"), "Send pick", Press::Primary, fresh)
            .tooltip(tip("Send this take to the Job as your pick"))
            .when(fresh, |send| send.on_click(cx.listener(move |this, _, _, cx| {
                this.sending = Some(block.clone());
                cx.emit(BlockEvent::Vote { block: block.clone(), take: take.clone() });
                cx.notify();
            })));
        let (block, asked) = (id.to_string(), question.to_string());
        let ask = button(look, shape, format!("blocks-ask-takes:{id}"), "Ask for changes", Press::Quiet, true)
            .tooltip(tip("Ask the Job to change the takes"))
            .on_click(cx.listener(move |this, _, _, cx| {
                let at = this.begin(this.spot(&block));
                let section = this.section_of(&block);
                cx.emit(BlockEvent::Comment { quote: asked.clone(), block: block.clone(), section, at });
            }));
        let picked = cast.as_ref().and_then(|cast| takes.iter().find(|take| take.id == *cast)).map(|take| {
            labelled(
                div()
                    .id(SharedString::from(format!("blocks-picked:{id}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::STATUS_COMPLETED_SUCCESS))
                    .child(glyph(look, "circle-check", Size::Small, look.color(token::STATUS_COMPLETED_SUCCESS)))
                    .child(SharedString::from(format!("You picked {}", take.title))),
                Role::Status,
                format!("You picked {}", take.title),
            )
        });
        let said = self.said.clone().filter(|_| !sending).map(|why| super::super::acts::refusal(look, &format!("blocks-vote:{id}"), why));
        labelled(
            div()
                .id(SharedString::from(format!("blocks-takes:{id}")))
                .w_full()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_4))
                .child(row.gap(look.length(token::SPACE_3)).children(tiles))
                .child(div().flex().items_center().gap(look.length(token::SPACE_3)).child(labelled(send, Role::Button, "Send pick")).child(labelled(ask, Role::Button, "Ask for changes")).children(picked))
                .children(said),
            Role::RadioGroup,
            question.to_string(),
        )
        .into_any_element()
    }
}
