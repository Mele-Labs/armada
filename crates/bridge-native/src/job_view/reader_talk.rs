//! The talk about a page, drawn from Fleet's margin threads (`margin.rs` holds them): one thread a passage, opened in a
//! panel floating under its passage over the page, the held comments' bar at the page's foot, and the rounds of the talk in
//! the Job's thread. The page itself draws each thread's tint and badge (`web/reader.js`). An answer changes nothing on the
//! page; a suggested edit stands struck and added, in the page and in its thread, until he presses Accept; a resolved thread
//! leaves the page for its Decisions, and the page head's Resolved threads lists it.

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, Context, FontWeight, Hsla, KeyDownEvent, Role, SharedString};
use gpui_component::input::{Enter, Textarea};
use ipc::{MarginAct, MarginRoundKind, MarginState, MarginThread, MarginVoice, SuggestionHow, ThreadMargin};

use super::acts::{button, refusal, Tone};
use super::reader::Reader;
use super::rows::tip;
use super::sketch_card::mixed;
use super::margin::Pop;
use super::JobView;
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// The acts whose keys the chips under a comment and on the held bar show, as he has them bound.
const SEND_NOW: &str = "send_message";
const SEND_HELD: &str = "margin_send_held";
/// Under a thread he pressed Make this change on, until the agent answers.
const ASKED: &str = "Asked for the change";
/// Under a thread whose newest words are his and went, until the agent answers: while its turn runs, and before.
const REPLYING: &str = "The agent is replying";
const SENT: &str = "Sent to the agent";

fn glyph(look: &Look, name: &str, ink: Hsla) -> gpui::Svg {
    gpui::svg().path(icon_path(name)).flex_none().size(look.length(token::TEXT_SM)).text_color(ink)
}

/// Where a thread stands, as a glyph and the words its tooltip says.
fn state_of(state: MarginState) -> (&'static str, &'static str, Token) {
    match state {
        MarginState::Open => ("message-square", "Sent, the agent has not answered", token::FG_MUTED),
        MarginState::Answered => ("message-square-text", "Answered, the page is unchanged", token::ACCENT),
        MarginState::Suggested => ("file-diff", "A change waits for your Accept", token::YOU),
        MarginState::Held => ("clock", "Held until you send held comments", token::YOU),
        MarginState::Settled => ("check", "Resolved", token::STATUS_COMPLETED_SUCCESS),
    }
}

/// A round of talk, as a glyph and the words its tooltip says.
fn round_of(kind: MarginRoundKind) -> (&'static str, &'static str) {
    match kind {
        MarginRoundKind::Comments => ("message-square", "Comments in the margin"),
        MarginRoundKind::Change => ("file-diff", "A change to the page"),
        MarginRoundKind::Accepted => ("check", "A change accepted"),
        MarginRoundKind::Rejected => ("ban", "A change rejected"),
        MarginRoundKind::Settled => ("check", "Resolved"),
        MarginRoundKind::SentBack => ("reply", "Sent back from the page"),
    }
}

fn small(look: &Look, ink: Token, words: impl Into<SharedString>) -> gpui::Div {
    div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(ink)).child(words.into())
}

/// One line of a thread: who said it, when, and the words. Who is the name alone: the registry keeps the human figure
/// and the robot's head for other meanings.
fn said(look: &Look, key: String, by: MarginVoice, at: &ipc::Instant, words: &str, held: bool) -> AnyElement {
    let (name, ink) = match by {
        MarginVoice::You => ("You", token::YOU),
        MarginVoice::Agent => ("Agent", token::ACCENT),
    };
    let when = crate::settings::time::stamp_at(at.as_str()).unwrap_or_default();
    let line = div()
        .id(SharedString::from(key))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .gap(look.length(token::SPACE_2))
                .child(small(look, ink, name).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))))
                .child(small(look, token::FG_SUBTLE, when))
                .when(held, |line| line.child(small(look, token::YOU, "Held"))),
        )
        .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(words.to_string())));
    labelled(line, Role::Comment, format!("{name}: {words}")).into_any_element()
}

/// The passage a thread is on, in his colour.
fn quote(look: &Look, words: &str, gone: bool) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_SM))
        .bg(if gone { look.color(token::BG_SUNKEN) } else { mixed(look, token::YOU, 0.12) })
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(look.color(token::FG_MUTED))
        .when(gone, |line| line.line_through())
        .child(quoted(words))
}

/// The words a thread is on, quoted, or the chart it is on where it quotes none: a note on a whole chart.
fn quoted(words: &str) -> SharedString {
    if words.is_empty() { SharedString::from("The chart") } else { SharedString::from(format!("\u{201c}{words}\u{201d}")) }
}

/// One line of a suggested edit: the words taken out or put in, in the diff's colours.
fn change_line(look: &Look, added: bool, words: &str) -> AnyElement {
    let (bg, fg, sign) = if added { (token::DIFF_ADD_BG, token::DIFF_ADD_FG, "+") } else { (token::DIFF_DEL_BG, token::DIFF_DEL_FG, "\u{2212}") };
    div()
        .flex()
        .gap(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_2))
        .py(look.length(token::SPACE_1))
        .bg(look.color(bg))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(look.color(fg))
        .child(div().flex_none().child(sign))
        .child(div().flex_1().min_w_0().when(!added, |line| line.line_through()).child(SharedString::from(words.to_string())))
        .into_any_element()
}

/// A box he types in, framed as the composer frames one: in the accent while it is the comment being begun.
fn typing_box(look: &Look, focused: bool) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .p(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(if focused { token::ACCENT } else { token::BORDER_DEFAULT }))
        .bg(look.color(token::BG_SUNKEN))
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .text_color(look.color(token::FG_DEFAULT))
}

impl JobView {
    /// A page and the talk on it: the panel floating over the page while one is open, and under the page the bar of the
    /// comments he holds, what Fleet refused, and `pins`, notes he left on the page before it had talk of its own.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn margin_page(&self, id: &SharedString, name: &str, held: &Reader, view: gpui::Stateful<gpui::Div>, pins: Vec<AnyElement>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let over = self.margin_over(id, name, held, look, cx);
        let foot = self.margin_foot(id, name, held, pins, look, cx);
        div().flex_1().min_h_0().min_w_0().flex().flex_col().child(view.children(over.into_iter().flatten())).children(foot).into_any_element()
    }

    /// The panel over the page, under the passage it is on, and under the panel a layer over the whole page that closes it
    /// on a press and holds the page still as its picture meanwhile, as a live page cannot be drawn over.
    pub(super) fn margin_over(&self, id: &SharedString, name: &str, held: &Reader, look: &Look, cx: &Context<Self>) -> Option<Vec<AnyElement>> {
        let margin = &held.margin;
        let pop = margin.pop.as_ref()?;
        // Over a block page wide enough for its gutter, a thread or a new comment opens as its note's card there.
        let open = match &pop.what {
            Pop::Thread(thread) => Some(super::blocks::Open::Thread(thread.clone())),
            Pop::New => Some(super::blocks::Open::New),
            Pop::Resolved => None,
        };
        let card = open.and_then(|open| {
            let page = self.blocks_talk(id, held, cx)?;
            let weak = page.downgrade();
            match page.read(cx).talk(&open, weak, cx) {
                super::blocks::Talk::Card(card) => Some(card),
                super::blocks::Talk::Under => None,
            }
        });
        let (content, said): (AnyElement, &'static str) = match &pop.what {
            Pop::Thread(thread) => {
                let one = margin.open().find(|one| one.id == *thread)?;
                (self.margin_thread(id, name, one, margin, card.is_some(), look, cx), "Comment thread")
            }
            Pop::New => (self.margin_new_card(id, name, margin.new.as_ref()?, margin.busy, look, cx), "New comment"),
            Pop::Resolved => (self.margin_resolved_list(id, name, margin, look, cx), "Resolved threads"),
        };
        let frame = self.reader_page(id, name).and_then(|tab| tab.read(cx).frame(cx)).or_else(|| self.blocks_frame(id, held, cx));
        if let Some(card) = card {
            return Some(self.margin_card(id, name, margin, content, said, card, frame, look, cx));
        }
        let edge = look.length(token::SPACE_4);
        let wide = frame.map_or(look.length(token::W_DIALOG), |frame| look.length(token::W_DIALOG).min(frame.width - edge * 2.).max(px(0.)));
        let room = |frame: Option<gpui::Size<gpui::Pixels>>, top: gpui::Pixels| frame.map(|frame| (frame.height - top - edge).max(look.length(token::SPACE_12) * 4.));
        // Under its passage where the page said where it stands; at the page's top otherwise, the list at its right.
        let (left, top) = match (&pop.what, pop.at, frame) {
            (Pop::Resolved, _, Some(frame)) => ((frame.width - wide - edge).max(edge), look.length(token::SPACE_2)),
            (_, Some(at), frame) => {
                let left = px(at.left as f32).max(edge);
                let left = frame.map_or(left, |frame| left.min((frame.width - wide - edge).max(edge)));
                let top = px(at.bottom as f32) + look.length(token::SPACE_2);
                let top = frame.map_or(top, |frame| top.min((frame.height - look.length(token::SPACE_12) * 4. - edge).max(edge)));
                (left, top.max(edge))
            }
            _ => (edge, edge),
        };
        let (job, reader) = (id.clone(), name.to_string());
        let (job_esc, reader_esc) = (id.clone(), name.to_string());
        let scrim = div()
            .id(SharedString::from(format!("margin-scrim:{name}")))
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |this, _, window, cx| {
                this.margin_close(&job, &reader, window, cx);
            }))
            .into_any_element();
        let panel = labelled(
            div()
                .id(SharedString::from(format!("margin-panel:{name}")))
                .absolute()
                .left(left)
                .top(top)
                .w(wide)
                .when_some(room(frame, top), |panel, high| panel.max_h(high))
                .flex()
                .flex_col()
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_OVERLAY))
                .shadow(look.shadows(token::SHADOW_OVERLAY))
                .occlude()
                .overflow_y_scroll()
                // Esc in the panel closes it, as a press outside it does; what he typed stays.
                .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() && this.margin_close(&job_esc, &reader_esc, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .children(margin.said.clone().map(|why| div().px(look.length(token::SPACE_3)).pt(look.length(token::SPACE_3)).child(refusal(look, &format!("margin:{name}"), why))))
                .child(content),
            Role::Dialog,
            said,
        )
        .into_any_element();
        Some(vec![scrim, panel])
    }

    /// The thread or the comment open as its note's card in a block page's gutter: it grows from the note's size, leftward
    /// over the gap short of the words it is on and down, its top and right edge where the note stood. A press outside it
    /// closes it, as Esc does.
    #[allow(clippy::too_many_arguments)]
    fn margin_card(&self, id: &SharedString, name: &str, margin: &super::margin::Margin, content: AnyElement, said: &'static str, card: super::blocks::TalkCard, frame: Option<gpui::Size<gpui::Pixels>>, look: &Look, cx: &Context<Self>) -> Vec<AnyElement> {
        let edge = look.length(token::SPACE_4);
        // Left over the gap as far as the words allow, half its width at most; down as far as its thread needs.
        let room = card.at.left() - card.reach;
        let extra = if room < look.length(token::SPACE_8) { px(0.) } else { room.min(card.at.size.width * 0.5) };
        let wide = card.at.size.width + extra;
        let top = card.at.top();
        let most = frame.map_or(px(f32::MAX), |frame| (frame.height - top - edge).max(look.length(token::SPACE_12) * 4.));
        let holds = card.holds.get().size.height;
        let high = if holds > px(0.) { holds.min(most) } else { card.rest.height };
        let rest = card.rest;
        let told = |cell: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>, page: gpui::WeakEntity<super::blocks::BlockPage>| {
            gpui::canvas(
                move |bounds, _, cx| {
                    if cell.replace(bounds) != bounds {
                        let page = page.clone();
                        cx.defer(move |cx| {
                            page.update(cx, |_, cx| cx.notify()).ok();
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };
        let (job, reader) = (id.clone(), name.to_string());
        let (job_esc, reader_esc) = (id.clone(), name.to_string());
        let scrim = div()
            .id(SharedString::from(format!("margin-scrim:{name}")))
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |this, _, window, cx| {
                this.margin_close(&job, &reader, window, cx);
            }))
            .into_any_element();
        let words = div()
            .id(SharedString::from(format!("margin-card-words:{name}")))
            .absolute()
            .top_0()
            .right_0()
            .w(wide)
            .max_h(most)
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .children(margin.said.clone().map(|why| div().px(look.length(token::SPACE_3)).pt(look.length(token::SPACE_3)).child(refusal(look, &format!("margin:{name}"), why))))
            .child(content)
            .child(told(card.holds.clone(), card.page.clone()));
        let grows = gpui::Animation::new(look.duration(token::DURATION_ENTER)).with_easing(gpui::ease_out_quint());
        let shown = div()
            .id(SharedString::from(format!("margin-card-shown:{name}")))
            .absolute()
            .top_0()
            .right_0()
            .w(wide)
            .h(high)
            .overflow_hidden()
            .rounded(card.corner)
            .bg(card.fill)
            .border(look.length(token::BORDER_WIDTH))
            .border_color(card.ink)
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .child(words)
            .child(told(card.open.clone(), card.page.clone()))
            .with_animation(SharedString::from(format!("margin-card:{name}:{}", card.turn)), grows, move |shown, t| shown.w(rest.width + (wide - rest.width) * t).h(rest.height + (high - rest.height) * t));
        let panel = labelled(
            div()
                .id(SharedString::from(format!("margin-panel:{name}")))
                .absolute()
                .left(card.at.right() - wide)
                .top(top)
                .w(wide)
                .h(high)
                .occlude()
                // Esc in the card closes it, as a press outside it does; what he typed stays.
                .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() && this.margin_close(&job_esc, &reader_esc, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .child(shown),
            Role::Dialog,
            said,
        )
        .into_any_element();
        vec![scrim, panel]
    }

    /// Under the page: the bar of the comments he holds, what Fleet refused where no panel shows it, and `pins`.
    fn margin_foot(&self, id: &SharedString, name: &str, held: &Reader, pins: Vec<AnyElement>, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let margin = &held.margin;
        let said = margin.said.clone().filter(|_| margin.pop.is_none()).map(|why| refusal(look, &format!("margin:{name}"), why));
        let bar = margin.holds().then(|| self.margin_held_bar(id, name, margin.busy, look, cx));
        if said.is_none() && bar.is_none() && pins.is_empty() {
            return None;
        }
        Some(
            div()
                .id(SharedString::from(format!("margin-foot:{name}")))
                .flex_none()
                .max_h(look.length(token::SPACE_12) * 4.)
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_2))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_BASE))
                .overflow_y_scroll()
                .children(said)
                .children(bar)
                .children(pins)
                .into_any_element(),
        )
    }

    /// The page head's way to the threads the page no longer marks: the resolved ones, and those whose passage is gone.
    pub(super) fn margin_resolved_button(&self, id: &SharedString, name: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (job, reader) = (id.clone(), name.to_string());
        let lit = self.reader_of(id, name).is_some_and(|held| held.margin.shows(&Pop::Resolved));
        labelled(
            super::head::icon_button(look, "margin-resolved", "list-checks", "Resolved threads".into(), lit, false)
                .id(SharedString::from(format!("margin-resolved:{name}")))
                .on_click(cx.listener(move |this, _, _, cx| this.margin_list(&job, &reader, cx))),
            Role::Button,
            "Resolved threads",
        )
        .into_any_element()
    }

    /// The panel as a list: each resolved thread with what came of it, then each open thread whose passage is gone, which
    /// opens it.
    fn margin_resolved_list(&self, id: &SharedString, name: &str, margin: &super::margin::Margin, look: &Look, cx: &Context<Self>) -> AnyElement {
        let done: Vec<AnyElement> = margin.threads.iter().filter(|one| one.state == MarginState::Settled).map(|one| self.margin_settled(name, one, look)).collect();
        let gone: Vec<AnyElement> = margin
            .open()
            .filter(|one| one.gone)
            .map(|one| {
                let (job, reader, thread) = (id.clone(), name.to_string(), one.id.clone());
                let words = quoted(&one.anchor.quote);
                labelled(
                    div()
                        .id(SharedString::from(format!("margin-gone:{name}:{}", one.id)))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .cursor_pointer()
                        .text_size(look.length(token::TEXT_SM))
                        .text_color(look.color(token::FG_MUTED))
                        .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
                        .tooltip(tip("The passage is gone from the page"))
                        .on_click(cx.listener(move |this, _, _, cx| this.margin_on(&job, &reader, &thread, cx)))
                        .child(glyph(look, "message-square", look.color(token::FG_MUTED)))
                        .child(div().flex_1().min_w_0().truncate().line_through().child(SharedString::from(words.clone()))),
                    Role::Button,
                    format!("Thread on {words}"),
                )
                .into_any_element()
            })
            .collect();
        let empty = (done.is_empty() && gone.is_empty()).then(|| small(look, token::FG_SUBTLE, "No thread on this page is resolved"));
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .p(look.length(token::SPACE_3))
            .children(empty)
            .children(done)
            .children(gone)
            .into_any_element()
    }

    /// The comments he holds wait here until he sends them together.
    fn margin_held_bar(&self, id: &SharedString, name: &str, busy: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (job, reader) = (id.clone(), name.to_string());
        let send = labelled(
            button(look, SharedString::from(format!("margin-send-held:{name}")), "Send held", Tone::Secondary, false, Some(&crate::keymap::shown(SEND_HELD)), !busy)
                .tooltip(tip("Send every held comment on this page to the agent"))
                .on_click(cx.listener(move |this, _, window, cx| this.margin_send_held(&job, &reader, window, cx))),
            Role::Button,
            "Send held",
        );
        labelled(
            div()
                .id(SharedString::from(format!("margin-held:{name}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .bg(mixed(look, token::YOU, 0.12))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(mixed(look, token::YOU, 0.4))
                .text_size(look.length(token::TEXT_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .child(glyph(look, "clock", look.color(token::YOU)))
                .child(div().flex_1().min_w_0().truncate().child("Held comments go together"))
                .child(send),
            Role::Group,
            "Held comments",
        )
        .into_any_element()
    }

    /// Not sent, Hold and Send now, under a comment or a reply that has words in it.
    #[allow(clippy::too_many_arguments)]
    fn margin_send_row(&self, id: &SharedString, name: &str, key: &str, thread: Option<&str>, busy: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let send = |hold: bool| {
            let (job, reader, thread) = (id.clone(), name.to_string(), thread.map(str::to_string));
            let (said, tone, chip) = if hold { ("Hold", Tone::Secondary, None) } else { ("Send now", Tone::Primary, Some(crate::keymap::shown(SEND_NOW))) };
            labelled(
                button(look, SharedString::from(format!("margin-{}:{key}", if hold { "hold" } else { "send" })), said, tone, false, chip.as_deref(), !busy)
                    .tooltip(tip(if hold { "Keep it until you send held comments" } else { "Send it to the agent now" }))
                    .on_click(cx.listener(move |this, _, window, cx| match &thread {
                        Some(thread) => this.margin_send_reply(&job, &reader, thread, hold, window, cx),
                        None => this.margin_send_new(&job, &reader, hold, window, cx),
                    })),
                Role::Button,
                said,
            )
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(small(look, token::FG_SUBTLE, "Not sent"))
            .child(div().flex().items_center().gap(look.length(token::SPACE_2)).child(send(true)).child(send(false)))
            .into_any_element()
    }

    /// The comment he is writing on words of the page, with the caret in it.
    #[allow(clippy::too_many_arguments)]
    fn margin_new_card(&self, id: &SharedString, name: &str, new: &super::margin::NewComment, busy: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let area = new.area.clone();
        let empty = area.read(cx).value().trim().is_empty();
        let (job, reader, job2, reader2) = (id.clone(), name.to_string(), id.clone(), name.to_string());
        let (job3, reader3) = (id.clone(), name.to_string());
        let close = labelled(
            super::head::icon_button(look, "margin-new-close", "x", "Drop this comment".into(), false, false)
                .id(SharedString::from(format!("margin-new-close:{name}")))
                .on_click(cx.listener(move |this, _, window, cx| this.margin_drop_new(&job3, &reader3, window, cx))),
            Role::Button,
            "Drop this comment",
        );
        let edge = area.clone();
        labelled(
            div()
                .id(SharedString::from(format!("margin-new:{name}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .p(look.length(token::SPACE_3))
                .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key != "escape" || event.keystroke.modifiers.modified() {
                        return;
                    }
                    // Esc drops an empty comment, and closes the panel on one with words in it, unsent and kept.
                    cx.stop_propagation();
                    if edge.read(cx).value().trim().is_empty() {
                        this.margin_drop_new(&job, &reader, window, cx);
                    } else {
                        this.margin_close(&job, &reader, window, cx);
                    }
                }))
                .capture_action(cx.listener(move |this, action: &Enter, window, cx| {
                    if action.secondary {
                        cx.stop_propagation();
                        this.margin_send_new(&job2, &reader2, false, window, cx);
                    }
                }))
                .child(div().flex().items_start().gap(look.length(token::SPACE_2)).child(quote(look, &new.anchor.quote, false)).child(close))
                .child(
                    typing_box(look, true).child(labelled(
                        div().id(SharedString::from(format!("margin-new-box:{name}"))).key_context(crate::keymap::TEXT_BOX).child(Textarea::new(&area).appearance(false).aria_label("Comment")),
                        Role::TextInput,
                        "Comment",
                    )),
                )
                .when(!empty, |card| card.child(self.margin_send_row(id, name, &format!("new:{name}"), None, busy, look, cx))),
            Role::Group,
            "New comment",
        )
        .into_any_element()
    }

    /// One thread, as its panel holds it: the passage and where it stands, what was said, a suggested edit, his reply, and
    /// its acts.
    #[allow(clippy::too_many_arguments)]
    fn margin_thread(&self, id: &SharedString, name: &str, one: &MarginThread, margin: &super::margin::Margin, fold: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let busy = margin.busy;
        let (icon, what, ink) = state_of(one.state);
        let key = format!("{name}:{}", one.id);
        let state = div()
            .id(SharedString::from(format!("margin-state:{key}")))
            .flex_none()
            .h(look.length(token::LEADING_XS))
            .flex()
            .items_center()
            .tooltip(tip(what))
            .child(glyph(look, icon, look.color(ink)));
        // Open as its note's card, the quote folds the card back into the note.
        let words = quote(look, &one.anchor.quote, one.gone);
        let words = if fold {
            let (job, reader) = (id.clone(), name.to_string());
            labelled(
                words
                    .id(SharedString::from(format!("margin-fold:{key}")))
                    .cursor_pointer()
                    .tooltip(tip("Close the thread"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.margin_close(&job, &reader, window, cx);
                    })),
                Role::Button,
                "Close the thread",
            )
            .into_any_element()
        } else {
            words.into_any_element()
        };
        let head = div().flex().items_start().gap(look.length(token::SPACE_2)).child(words).child(labelled(state, Role::Image, what));
        let gone = one.gone.then(|| small(look, token::FG_SUBTLE, "The passage is gone from the page"));
        let lines: Vec<AnyElement> = one.messages.iter().enumerate().map(|(at, said_)| said(look, format!("margin-said:{key}:{at}"), said_.by, &said_.at, &said_.text, said_.held)).collect();

        let pending = one.suggestion.as_ref().filter(|edit| edit.decided.is_none());
        let suggestion = one.suggestion.as_ref().map(|edit| {
            let decided = edit.decided.as_ref().map(|done| match (done.how, done.revision) {
                (SuggestionHow::Accepted, Some(revision)) => format!("Accepted, in revision {revision}"),
                (SuggestionHow::Accepted, None) => "Accepted".to_string(),
                (SuggestionHow::Rejected, _) => "Rejected, the page is unchanged".to_string(),
            });
            let answer = |accept: bool| {
                let (job, reader, thread) = (id.clone(), name.to_string(), one.id.clone());
                let (said, tone) = if accept { ("Accept", Tone::Primary) } else { ("Reject", Tone::Secondary) };
                labelled(
                    button(look, SharedString::from(format!("margin-{}:{key}", said.to_lowercase())), said, tone, false, None, !busy)
                        .tooltip(tip(if accept { "Write this change into the page" } else { "Leave the page as it is" }))
                        .on_click(cx.listener(move |this, _, window, cx| this.margin_do(&job, &reader, &thread, if accept { MarginAct::Accept } else { MarginAct::Reject }, window, cx))),
                    Role::Button,
                    said,
                )
            };
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .child(div().flex().flex_col().rounded(look.length(token::RADIUS_MD)).overflow_hidden().child(change_line(look, false, &edit.struck)).child(change_line(look, true, &edit.added)))
                .when_some(decided, |block, said| block.child(small(look, token::FG_SUBTLE, said)))
                .when(pending.is_some(), |block| block.child(div().flex().gap(look.length(token::SPACE_2)).child(answer(true)).child(answer(false))))
        });

        let reply = margin.replies.get(&one.id).map(|(area, _)| {
            let empty = area.read(cx).value().trim().is_empty();
            let (job, thread) = (id.clone(), one.id.clone());
            let reader = name.to_string();
            let (job_esc, reader_esc) = (id.clone(), name.to_string());
            typing_box(look, false)
                .id(SharedString::from(format!("margin-reply-frame:{key}")))
                .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
                        cx.stop_propagation();
                        this.margin_close(&job_esc, &reader_esc, window, cx);
                    }
                }))
                .capture_action(cx.listener(move |this, action: &Enter, window, cx| {
                    if action.secondary {
                        cx.stop_propagation();
                        this.margin_send_reply(&job, &reader, &thread, false, window, cx);
                    }
                }))
                .child(labelled(
                    div().id(SharedString::from(format!("margin-reply:{key}"))).key_context(crate::keymap::TEXT_BOX).child(Textarea::new(area).appearance(false).aria_label("Reply")),
                    Role::TextInput,
                    "Reply",
                ))
                .when(!empty, |frame| frame.child(self.margin_send_row(id, name, &key, Some(&one.id), busy, look, cx)))
        });

        // Fleet's answer to Make this change leaves the thread as it stood, so the thread says the ask went until the agent answers.
        let asked = margin.asked.contains(&one.id);
        let waiting_line = margin.waits(one).then(|| self.margin_waiting(id, name, &one.id, asked, look, cx));

        // Make this change and Resolve stand in the same place on every thread.
        let act = |change: bool| {
            let (job, reader, thread) = (id.clone(), name.to_string(), one.id.clone());
            let (said, tone, tooltip) = if change { ("Make this change", Tone::Secondary, "Ask the agent to change the page") } else { ("Resolve", Tone::Ghost, "Close this thread and keep what came of it in Decisions") };
            let live = !busy && !(change && (pending.is_some() || asked));
            labelled(
                button(look, SharedString::from(format!("margin-{}:{key}", if change { "change" } else { "settle" })), said, tone, false, None, live)
                    .tooltip(tip(tooltip))
                    .when(live, |button| {
                        button.on_click(cx.listener(move |this, _, window, cx| this.margin_do(&job, &reader, &thread, if change { MarginAct::MakeChange } else { MarginAct::Settle { outcome: None } }, window, cx)))
                    }),
                Role::Button,
                said,
            )
        };
        let acts = div().flex().gap(look.length(token::SPACE_2)).child(act(true)).child(act(false));

        let label = if one.anchor.quote.is_empty() { "Thread on the chart".to_string() } else { format!("Thread on \u{201c}{}\u{201d}", one.anchor.quote) };
        labelled(
            div()
                .id(SharedString::from(format!("margin-thread:{key}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .p(look.length(token::SPACE_3))
                .child(head)
                .children(gone)
                .children(lines)
                .children(suggestion)
                .children(waiting_line)
                .children(reply)
                .child(acts),
            Role::Group,
            label,
        )
        .into_any_element()
    }

    /// Under a thread that waits on the agent: the Job's working mark while its turn runs, else the glyph of a thread
    /// sent and not answered, as the comment is read when the next turn starts.
    fn margin_waiting(&self, id: &SharedString, name: &str, thread: &str, asked: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let working = self.working(id, cx);
        let words = match (asked, working) {
            (true, _) => ASKED,
            (false, true) => REPLYING,
            (false, false) => SENT,
        };
        let turning = working.then(|| self.kept_frames(&super::margin::working_key(id, name, thread))).flatten();
        let (mark, tooltip) = match turning {
            Some(mark) => (mark, "Working"),
            None => (
                gpui::svg().path(icon_path("message-square")).flex_none().size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED)).into_any_element(),
                "The agent reads it when its next turn starts",
            ),
        };
        let key = format!("{name}:{thread}");
        labelled(
            div()
                .id(SharedString::from(format!("margin-waiting:{key}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .child(div().id(SharedString::from(format!("margin-waiting-mark:{key}"))).flex_none().flex().items_center().tooltip(tip(tooltip)).child(mark))
                .child(small(look, token::FG_MUTED, words)),
            Role::Status,
            words,
        )
        .into_any_element()
    }

    /// A resolved thread, in the Resolved threads list: what came of it, kept in the page's Decisions.
    fn margin_settled(&self, name: &str, one: &MarginThread, look: &Look) -> AnyElement {
        let words = one.outcome.clone().unwrap_or_else(|| one.anchor.quote.clone());
        labelled(
            div()
                .id(SharedString::from(format!("margin-settled:{name}:{}", one.id)))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_SM))
                .text_color(look.color(token::FG_MUTED))
                .child(glyph(look, "check", look.color(token::STATUS_COMPLETED_SUCCESS)))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(words.clone())))
                .child(small(look, token::ACCENT, "In Decisions").flex_none()),
            Role::Group,
            words,
        )
        .into_any_element()
    }

    /// One round of the talk on a page, in the Job's thread: one line, with Open to the margin. The round that waits on
    /// him is tinted in his colour. A page sent back shows each note whole, with Open to its passage.
    pub(super) fn margin_round(&self, card: &ThreadMargin, look: &Look, cx: &Context<Self>) -> AnyElement {
        if card.kind == MarginRoundKind::SentBack {
            return self.margin_sent_card(card, look, cx);
        }
        let waits = card.waits_on_you;
        let (icon, what) = round_of(card.kind);
        let (page, thread) = (card.page.clone(), card.threads.first().cloned());
        let open = labelled(
            button(look, SharedString::from(format!("round-open:{}", card.id)), "Open", if waits { Tone::Secondary } else { Tone::Ghost }, false, None, true)
                .tooltip(tip("Open the page with its margin"))
                .on_click(cx.listener(move |this, _, window, cx| this.margin_open(&page, thread.as_deref(), None, window, cx))),
            Role::Button,
            "Open",
        );
        let glyph_ = labelled(
            div().id(SharedString::from(format!("round-kind:{}", card.id))).flex_none().flex().items_center().tooltip(tip(what)).child(glyph(look, icon, look.color(if waits { token::YOU } else { token::FG_MUTED }))),
            Role::Image,
            what,
        );
        labelled(
            div()
                .id(SharedString::from(format!("round:{}", card.id)))
                .w_full()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(if waits { mixed(look, token::YOU, 0.45) } else { look.color(token::BORDER_SUBTLE) })
                .bg(if waits { mixed(look, token::YOU, 0.10) } else { look.color(token::BG_RAISED) })
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .child(glyph_)
                .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(card.title.clone())))
                .child(div().flex_1().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).child(SharedString::from(card.summary.clone())))
                .child(open),
            Role::Article,
            format!("{}: {}", card.title, card.summary),
        )
        .into_any_element()
    }

    /// What he sent back from a page: the page, and for each note the section, the passage and the whole note, with
    /// Open to that spot. Fleet's line for the agent and the page's path are never shown.
    fn margin_sent_card(&self, card: &ThreadMargin, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (page, thread) = (card.page.clone(), card.threads.first().cloned());
        let open = labelled(
            button(look, SharedString::from(format!("sent-open:{}", card.id)), "Open", Tone::Secondary, false, None, true)
                .tooltip(tip("Open the page"))
                .on_click(cx.listener(move |this, _, window, cx| this.margin_open(&page, thread.as_deref(), None, window, cx))),
            Role::Button,
            "Open",
        );
        let chip = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_BADGE))
            .px(look.length(token::SPACE_2))
            .rounded_full()
            .bg(mixed(look, token::YOU, 0.16))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(mixed(look, token::YOU, 0.4))
            .text_size(look.length(token::TEXT_2XS))
            .text_color(look.color(token::YOU))
            .child(gpui::svg().path(icon_path("reply")).flex_none().size(look.length(token::TEXT_2XS)).text_color(look.color(token::YOU)))
            .child("Sent back");
        let notes: Vec<AnyElement> = card
            .notes
            .iter()
            .enumerate()
            .map(|(at, note)| {
                let (page, thread, passage) = (card.page.clone(), note.thread.clone(), note.passage.clone());
                let open = labelled(
                    button(look, SharedString::from(format!("sent-open:{}:{at}", card.id)), "Open", Tone::Ghost, false, None, true)
                        .tooltip(tip("Open the page at this passage"))
                        .on_click(cx.listener(move |this, _, window, cx| this.margin_open(&page, thread.as_deref(), passage.as_deref(), window, cx))),
                    Role::Button,
                    "Open at the passage",
                );
                div()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_2))
                    .when(at > 0, |note| note.pt(look.length(token::SPACE_3)).border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_2))
                            .child(small(look, token::FG_MUTED, note.section.clone().unwrap_or_default()).flex_1().min_w_0().truncate())
                            .child(open),
                    )
                    .when_some(note.passage.clone(), |block, passage| block.child(div().flex().child(quote(look, &passage, false))))
                    .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(note.note.clone())))
                    .into_any_element()
            })
            .collect();
        let card_ = labelled(
            div()
                .id(SharedString::from(format!("sent-card:{}", card.id)))
                .w_full()
                .max_w(look.length(token::W_DIALOG_WIDE))
                .flex()
                .flex_col()
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(mixed(look, token::YOU, 0.45))
                .bg(look.color(token::BG_RAISED))
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .px(look.length(token::SPACE_3))
                        .py(look.length(token::SPACE_2))
                        .bg(mixed(look, token::YOU, 0.14))
                        .child(glyph(look, "file-text", look.color(token::YOU)))
                        .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(card.title.clone())))
                        .child(chip)
                        .child(open),
                )
                .child(div().flex().flex_col().gap(look.length(token::SPACE_3)).p(look.length(token::SPACE_3)).children(notes)),
            Role::Article,
            format!("Sent back: {}", card.title),
        );
        div().w_full().flex().justify_end().child(card_).into_any_element()
    }
}
