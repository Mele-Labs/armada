//! The confirm dialog the Job head, the message box and the Jobs list's pinned rows open over the window, and what a Job
//! has in flight, which its list says.

use gpui::{
    anchored, deferred, div, prelude::*, Anchor, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent,
    MouseButton, Role, SharedString, Window,
};
use ipc::SessionRecord;

use crate::labels::labelled;
use crate::look::{token, ActiveLook};

/// What a Job has in flight, a line each: what ending it leaves where it stands.
pub(crate) fn in_flight_of(job: &SessionRecord) -> Vec<String> {
    job.in_flight.iter().map(|one| if one.state.is_empty() { one.label.clone() } else { format!("{}: {}", one.label, one.state) }).collect()
}

/// A dialog over the window (`Dialog` in Electron): a title, its words, a list, and two buttons.
/// Enter takes the confirm, which has the focus first; Esc and a press outside give it up.
pub(crate) struct Confirm {
    title: SharedString,
    body: Vec<SharedString>,
    list_name: SharedString,
    list: Vec<SharedString>,
    /// Which of the list's lines stand under the one before them, indented. Empty where none does.
    under: Vec<bool>,
    confirm: SharedString,
    cancel: SharedString,
    danger: bool,
    on_confirm: bool,
    focus: FocusHandle,
}

pub(crate) struct Decided;

impl EventEmitter<Decided> for Confirm {}
impl EventEmitter<DismissEvent> for Confirm {}

impl Focusable for Confirm {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Confirm {
    #[allow(clippy::too_many_arguments)]
    pub fn new(title: &str, body: &[&str], list: (&str, Vec<String>), confirm: &str, cancel: &str, danger: bool, cx: &mut Context<Self>) -> Self {
        Confirm {
            title: title.to_string().into(),
            body: body.iter().map(|line| line.to_string().into()).collect(),
            list_name: list.0.to_string().into(),
            list: list.1.into_iter().map(Into::into).collect(),
            under: Vec::new(),
            confirm: confirm.to_string().into(),
            cancel: cancel.to_string().into(),
            danger,
            on_confirm: true,
            focus: cx.focus_handle(),
        }
    }

    /// A list whose lines each stand under the one before them where `under` says so: the Jobs, and what each holds.
    pub fn with_under(mut self, under: Vec<bool>) -> Self {
        self.under = under;
        self
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => cx.emit(DismissEvent),
            "enter" => self.decide(self.on_confirm, cx),
            "left" | "right" | "tab" => {
                if event.keystroke.key != "tab" {
                    crate::ui_sounds::moved();
                }
                self.on_confirm = !self.on_confirm;
                cx.notify();
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn decide(&mut self, yes: bool, cx: &mut Context<Self>) {
        if yes {
            cx.emit(Decided);
        }
        cx.emit(DismissEvent);
    }
}

impl Render for Confirm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let room = crate::room::of(window, cx);
        let size = room.size;
        let button = |id: &'static str, label: SharedString, primary: bool, yes: bool, cx: &Context<Self>| {
            let fill = if primary {
                if self.danger { look.color(token::STATUS_COMPLETED_FAILED) } else { look.color(token::ACCENT) }
            } else {
                look.color(token::BG_RAISED)
            };
            let ring = self.on_confirm == yes;
            labelled(
                div()
                    .id(id)
                    .flex_none()
                    .flex()
                    .items_center()
                    .h(look.length(token::H_CONTROL_LG))
                    .px(look.length(token::SPACE_4))
                    .rounded(look.length(token::RADIUS_LG))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(if ring { look.color(token::ACCENT) } else { look.color(token::BORDER_DEFAULT) })
                    .bg(fill)
                    .text_size(look.length(token::TEXT_SM))
                    .text_color(if primary { look.color(token::TEXT_ON_ACCENT) } else { look.color(token::FG_DEFAULT) })
                    .cursor_pointer()
                    .child(label.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.decide(yes, cx))),
                Role::Button,
                label,
            )
        };
        let list = (!self.list.is_empty()).then(|| {
            labelled(
                div()
                    .id("confirm-list")
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1))
                    .children(self.list.iter().enumerate().map(|(at, row)| {
                        let under = self.under.get(at).copied().unwrap_or(false);
                        div().when(under, |line| line.pl(look.length(token::SPACE_4))).text_size(look.length(token::TEXT_XS)).text_color(look.color(if !self.under.is_empty() && !under { token::FG_DEFAULT } else { token::FG_MUTED })).child(row.clone())
                    })),
                Role::List,
                self.list_name.clone(),
            )
        });
        let panel = div()
            .id("confirm")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(look.length(token::W_DIALOG))
            .max_w_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_4))
            .p(look.length(token::SPACE_6))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_OVERLAY))
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .text_color(look.color(token::FG_DEFAULT))
            .child(div().text_size(look.length(token::TEXT_BASE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(self.title.clone()))
            .children(self.body.iter().map(|line| div().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(line.clone())))
            .children(list)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(look.length(token::SPACE_2))
                    .child(button("confirm-cancel", self.cancel.clone(), false, false, cx))
                    .child(button("confirm-yes", self.confirm.clone(), true, true, cx)),
            );
        deferred(
            anchored().position(room.origin).anchor(Anchor::TopLeft).child(
                labelled(
                    div()
                        .id("scrim")
                        .occlude()
                        .w(size.width)
                        .h(size.height)
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(look.color(token::SCRIM))
                        .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
                        .child(panel),
                    Role::Dialog,
                    self.title.clone(),
                ),
            ),
        )
        .with_priority(2)
    }
}
