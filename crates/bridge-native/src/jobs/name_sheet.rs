//! Start a sub project: the sheet the row menu's Start a sub project (⇧S) opens, centred over the window on a scrim as Quick
//! dispatch's is. A header band names it; one compact row each for the Jobs selected or the row alone; one box, Goal, in his
//! words over several lines, which names the sub project too; the features those Jobs write to now; and Start it. ↵ adds a
//! line and ⌘↵ starts it. Turn into orchestrator (⇧O) opens the same sheet for one running Job. Esc or a press on the scrim
//! leaves. A refusal is said in the sheet.

use super::*;
use crate::titlebar::parts::{kbd, Btn, Weight};
use gpui_component::input::{Textarea, TextareaState};

/// The draft's place, so a goal typed and left is there when the sheet opens again.
const KEEP: &str = "jobs:sub-project-goal";

/// What the sheet starts.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum For {
    /// A sub project of these Jobs, in his order.
    Start(Vec<SharedString>),
    /// A sub project this running Job coordinates.
    Turn(SharedString),
}

impl For {
    fn ids(&self) -> &[SharedString] {
        match self {
            For::Start(ids) => ids,
            For::Turn(id) => std::slice::from_ref(id),
        }
    }

    /// What the sheet is called, for VoiceOver and a walk.
    fn named(&self) -> &'static str {
        match self {
            For::Start(_) => "Start a sub project",
            For::Turn(_) => "Turn into orchestrator",
        }
    }

    /// The draft's place: one for a new sub project, one for each Job turned.
    fn keep(&self) -> String {
        match self {
            For::Start(_) => KEEP.to_string(),
            For::Turn(id) => format!("jobs:orchestrator-goal:{id}"),
        }
    }
}

pub(crate) struct NameSheet {
    list: gpui::WeakEntity<JobsList>,
    purpose: For,
    field: Entity<TextareaState>,
    frame: FocusHandle,
    refused: Option<SharedString>,
    sending: bool,
    _subs: Vec<Subscription>,
}

impl gpui::EventEmitter<DismissEvent> for NameSheet {}

impl NameSheet {
    pub(super) fn new(list: gpui::WeakEntity<JobsList>, purpose: For, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Four lines tall, growing to eight, then it scrolls.
        let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(4, 8).placeholder("Goal"));
        let keep = purpose.keep();
        if let Some(kept) = crate::drafts::kept(&keep, cx) {
            field.update(cx, |input, cx| input.set_value(kept, window, cx));
        }
        let typed = cx.subscribe_in(&field, window, move |this, field, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                let words = field.read(cx).value().to_string();
                crate::drafts::keep(&keep, &words, cx);
                if this.refused.take().is_some() {
                    cx.notify();
                }
            }
            // ↵ adds a line; ⌘↵ starts it.
            InputEvent::PressEnter { secondary: true, .. } => this.start(window, cx),
            _ => {}
        });
        // Esc leaves before the text box can take it.
        let me = cx.entity().downgrade();
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key != "escape" {
                return;
            }
            let Some(me) = me.upgrade() else { return };
            me.update(cx, |this, cx| {
                if this.frame.contains_focused(window, cx) {
                    cx.emit(DismissEvent);
                }
            });
        });
        let first = field.clone();
        window.defer(cx, move |window, cx| first.update(cx, |input, cx| input.focus(window, cx)));
        NameSheet { list, purpose, field, frame: cx.focus_handle(), refused: None, sending: false, _subs: vec![typed, escape] }
    }

    /// The Jobs it groups, for a test.
    #[cfg(test)]
    pub(super) fn ids(&self) -> &[SharedString] {
        self.purpose.ids()
    }

    /// The goal in the box, for a test to type.
    #[cfg(test)]
    pub(super) fn type_name(&mut self, goal: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |input, cx| input.set_value(goal.to_string(), window, cx));
    }

    /// ⌘↵ or Start it: Fleet keeps the sub project and the sheet goes, or says why not and stays.
    pub(super) fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sending {
            return;
        }
        let Some(list) = self.list.upgrade() else { return };
        let goal = self.field.read(cx).value().trim().to_string();
        self.sending = true;
        let purpose = self.purpose.clone();
        let sent = list.update(cx, |list, cx| match &purpose {
            For::Start(ids) => list.start_sub_project(ids, &goal, cx),
            For::Turn(id) => list.turn_into_orchestrator(id, &goal, cx),
        });
        let keep = purpose.keep();
        cx.spawn_in(window, async move |this, cx| {
            let answer = sent.await;
            let _ = this.update(cx, |this, cx| {
                this.sending = false;
                match answer {
                    Ok(()) => {
                        crate::drafts::clear(&keep, cx);
                        cx.emit(DismissEvent);
                    }
                    Err(why) => this.refused = Some(why.into()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The features the Jobs write to now, each with the titles of those Jobs, from their rows.
    fn comes_with(&self, cx: &App) -> Vec<(SharedString, SharedString)> {
        let Some(list) = self.list.upgrade() else { return Vec::new() };
        let list = list.read(cx);
        let ids = self.purpose.ids();
        leads::shelves(&list.jobs)
            .into_iter()
            .filter_map(|shelf| {
                let titles: Vec<String> = ids.iter().filter(|id| shelf.jobs.contains(&id.as_ref())).filter_map(|id| list.record(id)).map(|job| titled(job.title.as_deref())).collect();
                (!titles.is_empty()).then(|| (SharedString::from(shelf.title.to_string()), SharedString::from(titles.join(", "))))
            })
            .collect()
    }
}

impl Render for NameSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let glyph = look.length(token::SPACE_4);
        let mono = look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default();
        let focused = self.field.focus_handle(cx).is_focused(window);
        let accent = look.color(token::ACCENT);
        let glyph_of_sheet = match self.purpose {
            For::Start(_) => "boxes",
            For::Turn(_) => super::ORCHESTRATOR_GLYPH,
        };
        let field = labelled(
            div()
                .id("sub-project-goal")
                .flex_none()
                .py(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(if focused { accent } else { look.color(token::BORDER_DEFAULT) })
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_SM))
                .child(svg().path(icon_path(glyph_of_sheet)).flex_none().mt(look.length(token::SPACE_2)).size(glyph).text_color(look.color(token::FG_SUBTLE)))
                .child(div().flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).child(Textarea::new(&self.field).appearance(false).bordered(false))),
            Role::TextInput,
            "Goal",
        );
        let comes = self.comes_with(cx);
        let comes = (!comes.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .child(div().h(look.length(token::H_MENU_ITEM)).flex().items_center().px(look.length(token::SPACE_2)).text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child("Comes with"))
                .children(comes.into_iter().enumerate().map(|(at, (title, jobs))| {
                    let name: SharedString = format!("{title}, {jobs}").into();
                    labelled(
                        div()
                            .id(("comes-with", at))
                            .min_h(look.length(token::H_MENU_ITEM))
                            .py(look.length(token::SPACE_1))
                            .px(look.length(token::SPACE_2))
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_3))
                            .text_size(look.length(token::TEXT_SM))
                            .text_color(look.color(token::FG_DEFAULT))
                            .child(svg().path(icon_path("layers")).flex_none().size(glyph).text_color(look.color(token::FG_MUTED)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().truncate().child(title))
                                    .child(div().truncate().font_family(mono.clone()).text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(jobs)),
                            ),
                        Role::ListItem,
                        name,
                    )
                }))
        });
        let refusal = self.refused.clone().map(|why| labelled(div().id("sub-project-refused").text_color(look.color(token::ERROR)).child(why.clone()), Role::Alert, why));
        let start = Btn::new("sub-project-start", "Start it", Weight::Primary)
            .icon("check")
            .pending(self.sending)
            .draw(look, cx)
            .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)))
            .child(kbd(crate::keymap::shown("send_message"), look));
        let foot = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(div().flex_1().min_w_0().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).children(refusal))
            .child(labelled(start, Role::Button, "Start it"));
        // The header band runs across the whole top.
        let title = self.purpose.named();
        let band = div()
            .flex_none()
            .h(look.length(token::H_CONTROL_LG))
            .px(look.length(token::SPACE_4))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_RAISED))
            .child(svg().path(icon_path(glyph_of_sheet)).flex_none().size(glyph).text_color(accent))
            .child(labelled(
                div().id("sub-project-title").flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight::SEMIBOLD).text_color(look.color(token::FG_DEFAULT)).child(title),
                Role::Heading,
                title,
            ))
            .child(kbd("Esc", look));
        // The Jobs it groups: a row each, the state's glyph then the title.
        let jobs: Vec<(SharedString, &'static str, crate::look::Token, SharedString)> = match self.list.upgrade() {
            Some(list) => {
                let list = list.read(cx);
                self.purpose
                    .ids()
                    .iter()
                    .filter_map(|id| list.record(id))
                    .map(|job| {
                        let (mark, said) = match mark_of(job) {
                            Some(mark) => {
                                let (glyph, said) = glyph_of(mark.state, None);
                                (Some((glyph, hue_of(mark.state))), said)
                            }
                            None => (None, SharedString::default()),
                        };
                        let (glyph, hue) = mark.unwrap_or(("circle-dashed", token::FG_MUTED));
                        (SharedString::from(titled(job.title.as_deref())), glyph, hue, said)
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        let picked = div()
            .id("sub-project-jobs")
            .flex_none()
            .max_h(look.length(token::H_MENU_ITEM) * 6.)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(jobs.into_iter().enumerate().map(|(at, (title, mark, hue, said))| {
                let name: SharedString = if said.is_empty() { title.clone() } else { format!("{title}, {said}").into() };
                let state = div().id(("sub-project-job-state", at)).flex_none().child(svg().path(icon_path(mark)).size(glyph).text_color(look.color(hue)));
                let state = if said.is_empty() { state.into_any_element() } else { state.tooltip(crate::titlebar::parts::tip(said)).into_any_element() };
                labelled(
                    div()
                        .id(("sub-project-job", at))
                        .flex_none()
                        .h(look.length(token::H_MENU_ITEM))
                        .px(look.length(token::SPACE_2))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_3))
                        .text_size(look.length(token::TEXT_SM))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(state)
                        .child(div().flex_1().min_w_0().truncate().child(title)),
                    Role::ListItem,
                    name,
                )
            }));
        let view = crate::room::of(window, cx);
        let width = (look.length(token::PALETTE_WIDTH) * 1.75).min(view.size.width - look.length(token::SPACE_6));
        let frame = labelled(
            div()
                .id("sub-project-sheet")
                .track_focus(&self.frame)
                // A press on the sheet is not a press on the scrim.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .absolute()
                .top(view.size.height * 0.12)
                .left((view.size.width - width) / 2.)
                .w(width)
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_OVERLAY))
                .shadow(look.shadows(token::SHADOW_OVERLAY))
                .text_color(look.color(token::FG_DEFAULT))
                .font_family(look.font_stack(token::FONT_SANS).into_iter().next().unwrap_or_default())
                .child(band)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_3))
                        .p(look.length(token::SPACE_4))
                        .child(picked)
                        .child(field)
                        .children(comes)
                        .child(foot),
                ),
            Role::Dialog,
            title,
        );
        // A press on the scrim shuts the sheet. The layer is the app's room, as a walk's bar keeps its own place above it.
        let scrim = div().id("sub-project-scrim").absolute().inset_0().occlude().bg(look.color(token::SCRIM)).on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        deferred(anchored().position(view.origin).anchor(Anchor::TopLeft).child(div().id("sub-project-layer").relative().w(view.size.width).h(view.size.height).child(scrim).child(frame))).with_priority(4)
    }
}
