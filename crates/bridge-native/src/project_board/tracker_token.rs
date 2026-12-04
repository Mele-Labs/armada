//! The Issues block where a tracker lacks this Mac's token: which tracker, what to make and where, and the field to paste it
//! in, as a metric block asks for one (`metric_view.rs`). **The field is kept nowhere** and is dropped once the token is sent.
//! Under it, a quiet line for each repository whose tracker did not answer. The rows that read stand above both, and the
//! block is never blanked for either.

use gpui::{div, prelude::*, AnyElement, App, Context, Role, SharedString, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use ipc::{TrackerToken, UnansweredTracker};

use super::board::{Board, IssuesRead, Source, TokenField};
use super::model::{Press, Project};
use super::{mock, wire};
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::titlebar::parts::{glyph, tip, Btn, Weight};

/// The words a tracker's lines name it by: its mod's name, first letter raised.
fn tracker_said(tracker: &str) -> String {
    let mut letters = tracker.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// The repository an unanswered tracker belongs to, by the name the project gives it, or the project's own tracker.
fn unanswered_said(one: &UnansweredTracker, project: &Project) -> String {
    match &one.manifest_id {
        Some(id) => project.repositories.iter().find(|repository| repository.id == id.as_str()).map_or_else(|| id.as_str().to_string(), |repository| repository.name.clone()),
        None => "The project's tracker".to_string(),
    }
}

impl Board {
    /// What Fleet answered for the Issues block. Each tracker that wants a token gets its field.
    pub(super) fn apply_issues(&mut self, read: Result<IssuesRead, String>, cx: &mut Context<Self>) {
        self.issues = Some(read);
        self.prepare_tracker_fields(cx);
        cx.notify();
    }

    /// The trackers the Issues block says have no token on this Mac.
    fn wanting(&self) -> &[TrackerToken] {
        match &self.issues {
            Some(Ok(read)) => &read.ranked.needs_token,
            _ => &[],
        }
    }

    /// Every tracker that wants a token has an empty field; one that has its token, or is sending it, has none. The field is
    /// made where a window is, which is after this update.
    fn prepare_tracker_fields(&mut self, cx: &mut Context<Self>) {
        let waiting: Vec<String> = self.wanting().iter().map(|one| one.tracker.clone()).collect();
        self.tracker_fields.retain(|tracker, _| waiting.contains(tracker));
        let missing: Vec<String> = waiting.into_iter().filter(|tracker| !self.tracker_fields.contains_key(tracker) && !self.saving_trackers.contains_key(tracker)).collect();
        if missing.is_empty() {
            return;
        }
        let (window, this) = (self.window, cx.weak_entity());
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                let _ = this.update(cx, |board, cx| {
                    for tracker in missing {
                        board.tracker_field(tracker, window, cx);
                    }
                    cx.notify();
                });
            });
        });
    }

    fn tracker_field(&mut self, tracker: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.tracker_fields.contains_key(&tracker) {
            return;
        }
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("Paste the token");
            state.set_masked(true, window, cx);
            state
        });
        let held = tracker.clone();
        let sub = cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.save_tracker_token(&held, window, cx),
            // Save is off while the field is empty.
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        self.tracker_fields.insert(tracker, TokenField { input, _sub: sub });
    }

    /// Whether the paste field of `tracker` holds anything, which is all Save asks of it.
    pub(super) fn tracker_typed(&self, tracker: &str, cx: &App) -> bool {
        self.tracker_fields.get(tracker).is_some_and(|field| !field.input.read(cx).value().trim().is_empty())
    }

    /// Send the token typed for `tracker`, then ask for the issues again, so the block reads with it at once. The field is
    /// dropped at once, so the token is held by the request alone; a refusal brings back an empty field and Fleet's sentence.
    pub(super) fn save_tracker_token(&mut self, tracker: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving_trackers.contains_key(tracker) {
            return;
        }
        let Some(token) = self.tracker_fields.get(tracker).map(|field| field.input.read(cx).value().trim().to_string()).filter(|token| !token.is_empty()) else { return };
        self.tracker_fields.remove(tracker);
        self.tracker_refused.remove(tracker);
        window.focus(&self.root, cx);
        let held = tracker.to_string();
        let Some(port) = self.port(cx) else {
            if matches!(self.source, Source::Mock) {
                // The mock keeps it and reads again, as Fleet would: the tracker's issues join the rows.
                self.mock_asked.push(format!("save_tracker_token:{held}"));
                self.mock_asked.push("list_ranked_issues".to_string());
                if let Some(project) = self.project(cx) {
                    let read = if project.id == mock::SHOP { mock::shop_issues(true) } else { mock::issues_of(&project.id) };
                    self.apply_issues(Ok(read), cx);
                }
            }
            cx.notify();
            return;
        };
        let task = wire::save_tracker_token(port, tracker, token, cx);
        let tracker = held.clone();
        self.saving_trackers.insert(
            held,
            cx.spawn(async move |this, cx| {
                let answer = task.await;
                let _ = this.update(cx, |this, cx| {
                    this.saving_trackers.remove(&tracker);
                    match answer {
                        Ok(_) => this.read_issues(cx),
                        Err(why) => {
                            this.tracker_refused.insert(tracker, why.said);
                            this.prepare_tracker_fields(cx);
                        }
                    }
                    cx.notify();
                });
            }),
        );
        cx.notify();
    }

    /// What stands under the Issues block's rows: a prompt for each tracker that wants a token, then a line for each
    /// repository whose tracker did not answer. Nothing where Fleet said neither.
    pub(super) fn issues_notes(&self, project: &Project, look: &Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Ok(read)) = &self.issues else { return None };
        let (wanting, unanswered) = (&read.ranked.needs_token, &read.ranked.unanswered);
        if wanting.is_empty() && unanswered.is_empty() {
            return None;
        }
        let prompts: Vec<AnyElement> = wanting.iter().map(|one| self.tracker_prompt(one, look, cx)).collect();
        let lines = unanswered.iter().enumerate().map(|(at, one)| {
            let name = unanswered_said(one, project);
            let said = format!("{name}: {}", one.said);
            labelled(
                div()
                    .id(SharedString::from(format!("issues-unanswered-{at}")))
                    .flex()
                    .items_start()
                    .gap(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_2XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(labelled(div().id(SharedString::from(format!("issues-unanswered-{at}-state"))).flex_none().tooltip(tip("Did not answer")).child(glyph("unplug", look.length(token::SPACE_4), look.color(token::DEGRADED))), Role::Image, "Did not answer"))
                    .child(div().flex_1().min_w_0().child(SharedString::from(said.clone()))),
                Role::Status,
                said,
            )
            .into_any_element()
        });
        Some(div().flex().flex_col().gap(look.length(token::SPACE_3)).pt(look.length(token::SPACE_2)).children(prompts).children(lines).into_any_element())
    }

    /// Which tracker wants a token on this Mac, what to make and where, the field and Save, and Fleet's sentence where it
    /// refused the last one.
    fn tracker_prompt(&self, wanted: &TrackerToken, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let tracker = wanted.tracker.clone();
        let name = tracker_said(&tracker);
        let saving = self.saving_trackers.contains_key(&tracker);
        let typed = self.tracker_typed(&tracker, cx);
        let head = format!("{name} needs a token on this Mac");
        let group = head.clone();
        let how = div()
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_XS))
            .child(labelled(div().id(SharedString::from(format!("tracker-{tracker}-state"))).flex_none().tooltip(tip("No token on this Mac")).child(glyph("key", look.length(token::SPACE_4), look.color(token::DEGRADED))), Role::Image, "No token on this Mac"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1))
                    .child(labelled(div().id(SharedString::from(format!("tracker-{tracker}-head"))).child(SharedString::from(head.clone())), Role::Label, head))
                    .children(wanted.how.clone().map(|how| div().text_color(look.color(token::FG_MUTED)).child(SharedString::from(how)))),
            );
        let make = wanted.url.clone().map(|url| {
            let said = format!("Open {url}");
            labelled(
                Btn::new(SharedString::from(format!("tracker-{tracker}-make")), "Make one", Weight::Ghost).icon("external-link").draw(look, cx).tooltip(tip(said)).on_click(cx.listener(move |this, _, _, cx| this.press(Press::Url(url.clone()), cx))),
                Role::Link,
                format!("Make a token for {name}"),
            )
        });
        let field = self.tracker_fields.get(&tracker).map(|field| {
            labelled(
                div()
                    .id(SharedString::from(format!("tracker-{tracker}-token")))
                    .flex_1()
                    .min_w_0()
                    .h(look.length(token::H_CONTROL))
                    .px(look.length(token::SPACE_2))
                    .flex()
                    .items_center()
                    .rounded(look.length(token::RADIUS_LG))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_DEFAULT))
                    .bg(look.color(token::BG_RAISED))
                    .child(div().flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_XS)).child(Input::new(&field.input).appearance(false))),
                Role::TextInput,
                format!("Token for {name}"),
            )
        });
        let save = (field.is_some() || saving).then(|| {
            let held = tracker.clone();
            let button = Btn::new(SharedString::from(format!("tracker-{tracker}-save")), "Save", Weight::Primary).disabled(!typed).pending(saving).draw(look, cx).tooltip(tip("Keep the token in this Mac's keychain"));
            let button = if typed && !saving { button.on_click(cx.listener(move |this, _, window, cx| this.save_tracker_token(&held, window, cx))) } else { button };
            labelled(button, Role::Button, format!("Save the token for {name}"))
        });
        let refused = self.tracker_refused.get(&tracker).map(|said| {
            labelled(
                div()
                    .id(SharedString::from(format!("tracker-{tracker}-refused")))
                    .flex()
                    .items_start()
                    .gap(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_2XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(labelled(div().id(SharedString::from(format!("tracker-{tracker}-refused-state"))).flex_none().tooltip(tip("Refused")).child(glyph("ban", look.length(token::SPACE_4), look.color(token::DEGRADED))), Role::Image, "Refused"))
                    .child(div().flex_1().min_w_0().child(SharedString::from(said.clone()))),
                Role::Status,
                said.clone(),
            )
        });
        let prompt = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(how)
            .children(make.map(|make| div().flex().child(make)))
            .child(div().flex().items_center().gap(look.length(token::SPACE_2)).children(field).children(save))
            .children(refused);
        labelled(prompt.id(SharedString::from(format!("tracker-{tracker}-prompt"))), Role::Group, group).into_any_element()
    }
}
