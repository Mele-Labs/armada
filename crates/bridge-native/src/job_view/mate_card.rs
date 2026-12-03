//! A first mate's ask on the Needs you card over its message box. Its Talk is a Job's thread, so the card is the one card,
//! drawn as he picked for the first mate (`.armada/documents/first-mate-bridge.html`, 3 Dec 2026): the question in large
//! type, the Jobs it is about one line each, its read as one muted line, and answer rows with nothing chosen. Its pick is the
//! first option, the pixel first mate pointing at it; a chosen row becomes a field whose words change in place; the last row is
//! his own answer. Send stays grey until a row is chosen, and Enter sends: an option as it reads is its `choice`, changed
//! words or his own are `text`. Later puts the item after the rest.

use gpui::{div, prelude::*, px, AnyElement, App, Context, Entity, FocusHandle, FontWeight, Role, SharedString, Subscription, Window};
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use ipc::{AnswerWaiting, LaterWaiting, SessionId, WaitingItem};

use super::one_ask::Queued;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::titlebar::parts::{glyph, kbd, tip, Btn, Weight};

const ANSWER: &str = "/sessions/waiting/answer";
const LATER: &str = "/sessions/waiting/later";

/// The row he chose on the item in front, and the field its words are in.
pub(super) struct MateCard {
    field: Entity<TextareaState>,
    /// The item and the row, by place: past the options is his own answer.
    chosen: Option<(String, usize)>,
    /// The key of the switch that turns the first mate on and off, beside its name.
    runs: FocusHandle,
}

impl MateCard {
    pub(super) fn new(window: &mut Window, cx: &mut Context<JobView>) -> (Self, Subscription) {
        let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 4).submit_on_enter(true));
        let sends = cx.subscribe_in(&field, window, |this: &mut JobView, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.mate_send(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        (MateCard { field, chosen: None, runs: cx.focus_handle() }, sends)
    }
}

impl JobView {
    /// The switch beside the first mate's name, on its thread's strip: it writes the contract Settings writes, so the two read
    /// the same. Off, the view still opens on its last thread, and On starts it again. Space or Enter flips it from its key.
    pub(super) fn mate_switch(&self, job: &str, look: &Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.is_mate(job, cx) {
            return None;
        }
        let mate = self.list.read(cx).mate_view()?;
        let on = mate.read(cx).runs(cx)?;
        let said = if on { "First mate: on" } else { "First mate: off" };
        // Kept on his other Mac, it is switched there: this Mac's copy takes no save yet, so the switch only reads.
        let held = self.record(job, cx).and_then(|record| record.mac.clone()).map(|id| crate::pairing::macs(cx).iter().find(|one| one.id == id).map_or(id, |one| one.name.clone()));
        let flip = mate.clone();
        let keyed = mate.clone();
        let face = div()
            .id("first-mate-runs")
            .flex_none()
            .flex()
            .items_center()
            .px(look.length(token::SPACE_2))
            .track_focus(&self.mate.runs)
            .tab_stop(true)
            .child(crate::settings::view::switch_track(look, on, held.is_some()));
        let face = match held {
            Some(mac) => face.tooltip(tip(format!("{}. Kept on {mac}: switch it there", if on { "On" } else { "Off" }))),
            None => face
                .cursor_pointer()
                .tooltip(tip(if on { "On. Press to switch the first mate off" } else { "Off. Press to switch the first mate on" }))
                .on_click(move |_, _, cx| flip.update(cx, |mate, cx| mate.flip_runs(cx)))
                .on_key_down(move |event: &gpui::KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "space" | "enter") && !event.keystroke.modifiers.modified() {
                        keyed.update(cx, |mate, cx| mate.flip_runs(cx));
                        cx.stop_propagation();
                    }
                }),
        };
        Some(labelled(face, Role::Switch, said).into_any_element())
    }
}

impl JobView {
    /// Whether Job `job` is a project's first mate: its asks draw as the first mate's card.
    pub(super) fn is_mate(&self, job: &str, cx: &App) -> bool {
        self.record(job, cx).is_some_and(|record| record.operator)
    }

    /// The item in front of the first mate's card, which a message he sends now is about (`on_screen`).
    pub(super) fn mate_on_screen(&self, job: &str, cx: &App) -> Option<String> {
        if !self.is_mate(job, cx) {
            return None;
        }
        let queue = self.ask_queue(job, cx);
        queue.get(self.front_at(job, &queue)).map(|one| one.item.id.clone())
    }

    fn mate_item<'a>(&self, now: &Queued, cx: &'a App) -> Option<&'a WaitingItem> {
        self.record(now.job(), cx)?.waiting_for.iter().find(|one| one.id == now.item.id)
    }

    /// The row chosen on `item`, where it is the one he chose on.
    fn mate_chosen(&self, item: &str) -> Option<usize> {
        self.mate.chosen.as_ref().filter(|(on, _)| on == item).map(|(_, at)| *at)
    }

    /// Choose row `at`: its words go in the field, the caret at their end.
    fn mate_choose(&mut self, item: String, words: String, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.mate.chosen = Some((item, at));
        self.mate.field.update(cx, |input, cx| {
            let end = words.encode_utf16().count() as u32;
            input.set_value(words, window, cx);
            // `set_value` leaves the caret at the start; his words go after the option's.
            input.set_cursor_position(gpui_component::input::Position::new(0, end), window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// A digit on the card chooses that row. True where it did.
    pub(super) fn mate_key(&mut self, now: &Queued, digit: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(options) = self.mate_item(now, cx).map(|item| item.options.iter().map(|one| one.label.clone()).collect::<Vec<_>>()) else { return false };
        if !(1..=options.len() + 1).contains(&digit) {
            return false;
        }
        let words = options.get(digit - 1).cloned().unwrap_or_default();
        self.mate_choose(now.item.id.clone(), words, digit - 1, window, cx);
        true
    }

    /// Send the chosen row of the item in front: an option as it reads is its choice, changed words or his own are text.
    pub(super) fn mate_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let queue = self.ask_queue(&job, cx);
        let Some(now) = queue.get(self.front_at(&job, &queue)).cloned() else { return };
        let Some(at) = self.mate_chosen(&now.item.id) else { return };
        let options: Vec<String> = self.mate_item(&now, cx).map(|item| item.options.iter().map(|one| one.label.clone()).collect()).unwrap_or_default();
        let words = self.mate.field.read(cx).value().trim().to_string();
        let choice = options.get(at).filter(|label| **label == words).map(|_| at);
        if choice.is_none() && words.is_empty() {
            return;
        }
        let body = ipc::encode(&AnswerWaiting {
            session_id: SessionId::carried(now.job().to_string()),
            item_id: now.item.id.clone(),
            choice: choice.and_then(|at| u32::try_from(at).ok()),
            text: choice.is_none().then_some(words),
            mode: None,
            fixed: None,
            extras: Default::default(),
        });
        self.mate.chosen = None;
        self.settle_row(&now.item.id, ANSWER, body.map_err(|why| format!("{why:?}")), window, cx);
        window.focus(&self.dock_focus, cx);
    }

    /// Later: Fleet puts the item after the rest on the first mate's list and tells it.
    fn mate_later(&mut self, now: &Queued, window: &mut Window, cx: &mut Context<Self>) {
        self.mate.chosen = None;
        let body = ipc::encode(&LaterWaiting { session_id: SessionId::carried(now.job().to_string()), id: now.item.id.clone() });
        self.post(
            LATER.to_string(),
            body,
            window,
            cx,
            Box::new(|this, answer, _, cx| {
                if let Err(why) = answer {
                    this.tell_failed("Later did not take", why, cx);
                }
                cx.notify();
            }),
        );
        cx.notify();
    }

    /// The first mate's card: its question, the Jobs it is about, its read, the answer rows, Send and Later.
    pub(super) fn mate_ask(&self, now: &Queued, cx: &Context<Self>) -> AnyElement {
        let look = cx.look().clone();
        let operator = look.color(token::OPERATOR);
        let item = self.mate_item(now, cx);
        let options: Vec<String> = item.map(|item| item.options.iter().map(|one| one.label.clone()).collect()).unwrap_or_default();
        let read = item.and_then(|item| item.read.clone().or_else(|| item.first_mate.as_ref().and_then(|reading| reading.read.clone())));
        let about: Vec<String> = item
            .map(|item| if item.about_jobs.is_empty() { item.first_mate.as_ref().map(|reading| reading.about_jobs.clone()).unwrap_or_default() } else { item.about_jobs.clone() })
            .unwrap_or_default()
            .into_iter()
            .map(|id| id.as_str().to_string())
            .collect();
        let chosen = self.mate_chosen(&now.item.id);
        let each = px(1.5);
        let row = |at: usize| -> AnyElement {
            let on = chosen == Some(at);
            let own = at == options.len();
            let pick = at == 0 && !own;
            let name: SharedString = options.get(at).map_or("Your own answer".into(), |label| label.clone().into());
            let radio = div()
                .flex_none()
                .size(look.length(token::SPACE_3) + px(2.))
                .rounded_full()
                .border(if on { px(4.) } else { px(1.5) })
                .border_color(if on { operator } else { look.color(token::FG_MUTED) });
            let words: AnyElement = if on {
                labelled(
                    div().id("mate-field").flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).child(Textarea::new(&self.mate.field).appearance(false).aria_label(name.clone())),
                    Role::TextInput,
                    "Your answer",
                )
                .into_any_element()
            } else if own {
                div()
                    .flex_1()
                    .min_w_0()
                    .px(look.length(token::SPACE_2))
                    .py(px(2.))
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_DEFAULT))
                    .bg(look.color(token::BG_SUNKEN))
                    .text_color(look.color(token::FG_SUBTLE))
                    .child(name.clone())
                    .into_any_element()
            } else {
                div().flex_1().min_w_0().text_color(look.color(token::FG_DEFAULT)).child(name.clone()).into_any_element()
            };
            let (held, said) = (now.item.id.clone(), options.get(at).cloned().unwrap_or_default());
            let line = div()
                .id(("mate-answer", at))
                .relative()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .px(look.length(token::SPACE_3))
                .py(px(7.))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(if on { look.color(token::OPERATOR_EDGE) } else { look.color(token::BORDER_DEFAULT) })
                .bg(if on { look.color(token::OPERATOR_FAINT) } else { look.color(token::BG_OVERLAY) })
                .text_size(look.length(token::TEXT_SM))
                .when(!on, |line| line.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))))
                .when(!on, |line| line.on_click(cx.listener(move |this, _, window, cx| this.mate_choose(held.clone(), said.clone(), at, window, cx))))
                .when(pick, |line| {
                    line.child(
                        div()
                            .id(("mate-pick", at))
                            .absolute()
                            .left(-(crate::jobs::mate_sprite::width(each) + look.length(token::SPACE_2)))
                            .top(look.length(token::SPACE_2))
                            .tooltip(tip("My pick"))
                            .child(crate::jobs::mate_sprite::figure(each, operator)),
                    )
                })
                .child(radio)
                .child(words)
                .child(div().flex_none().w(look.length(token::SPACE_6)).flex().justify_end().when(at < 9, |key| key.child(kbd((at + 1).to_string(), &look))));
            labelled(line, Role::RadioButton, if pick { SharedString::from(format!("{name}, my pick")) } else { name }).into_any_element()
        };
        let rows: Vec<AnyElement> = (0..=options.len()).map(row).collect();
        let ready = chosen.is_some_and(|at| at < options.len() || !self.mate.field.read(cx).value().trim().is_empty());
        let send = {
            let button = Btn::new("mate-send", "Send", Weight::Secondary).disabled(!ready);
            let button = if ready { button.filled(operator) } else { button };
            labelled(button.draw(&look, cx).when(ready, |button| button.on_click(cx.listener(|this, _, window, cx| this.mate_send(window, cx)))).tooltip(tip("Send the chosen answer")), Role::Button, "Send")
        };
        let held = now.clone();
        let later = labelled(
            div()
                .id("mate-later")
                .flex_none()
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_SUBTLE))
                .cursor_pointer()
                .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
                .tooltip(tip("Bring this after the rest"))
                .on_click(cx.listener(move |this, _, window, cx| this.mate_later(&held, window, cx)))
                .child("Later"),
            Role::Button,
            "Later",
        );
        let jobs = self.mate_jobs(&about, &look, cx);
        let question = labelled(
            div()
                .id("ask-question")
                .text_size(look.length(token::TEXT_LG))
                .line_height(look.length(token::LEADING_LG))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(SharedString::from(now.item.name.clone())),
            Role::Heading,
            now.item.name.clone(),
        );
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(question)
            .children((!jobs.is_empty()).then(|| div().flex().flex_col().gap(px(2.)).children(jobs)))
            .children(read.map(|read| div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(read)))
            // The pixel first mate stands in the margin left of its pick.
            .child(labelled(div().id("mate-answers").mt(look.length(token::SPACE_1)).pl(look.length(token::SPACE_6)).flex().flex_col().gap(look.length(token::SPACE_1)).children(rows), Role::RadioGroup, "Answers"))
            .child(div().mt(look.length(token::SPACE_1)).pl(look.length(token::SPACE_6)).flex().items_center().gap(look.length(token::SPACE_3)).child(send).child(div().flex_1()).child(later))
            .into_any_element()
    }

    /// The Jobs an item is about, one line each: the state's glyph in its hue, the title, and the state in words.
    fn mate_jobs(&self, about: &[String], look: &Look, cx: &App) -> Vec<AnyElement> {
        about
            .iter()
            .filter_map(|id| self.record(id, cx))
            .map(|job| {
                let mark = crate::jobs::mark_of(job);
                let (name, said) = mark.as_ref().map(|mark| crate::jobs::glyph_of(mark.state, None)).unwrap_or(("circle", SharedString::default()));
                let hue = mark.as_ref().map_or(token::FG_MUTED, |mark| crate::jobs::hue_of(mark.state));
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_XS))
                    .child(glyph(name, look.length(token::TEXT_SM), look.color(hue)))
                    .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(job.title.clone().unwrap_or_default()))
                    .child(div().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).child(said))
                    .into_any_element()
            })
            .collect()
    }
}
