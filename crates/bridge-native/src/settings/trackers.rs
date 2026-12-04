//! Settings › Mods › Tracker: each tracker whose token a mod reads from this Mac's keychain, whether it is kept, and its
//! Add or Replace and Remove. `list_tracker_tokens`, `save_tracker_token` and `remove_tracker_token`.
//!
//! **A token is never kept as a draft**: its field has no `keep` key, and goes the moment the token is sent.

use std::collections::BTreeMap;

use gpui::{div, prelude::*, svg, AnyElement, App, Context, Entity, FocusHandle, Focusable, Hsla, Role, SharedString, Subscription, Task, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use ipc::TrackerTokenRow;

use super::overlay::SettingsOverlay;
use super::view::{bone, card, ghost_with, refusal, ringed, tip};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, Look};

/// The card's title, and the name VoiceOver reads for it.
pub const TITLE: &str = "Tracker tokens";

/// A row's keys: its Add or Replace, its Remove, and the Save of its open field.
const REPLACE: usize = 0;
const REMOVE: usize = 1;
const SAVE: usize = 2;

/// The field a token is pasted in, open under its row.
pub struct Field {
    pub input: Entity<InputState>,
    _sub: Subscription,
}

#[derive(Default)]
pub struct TrackersPage {
    /// What Fleet listed, or why it could not. `None` while it is read.
    pub rows: Option<Result<Vec<TrackerTokenRow>, String>>,
    /// The row whose field is open, by tracker.
    pub fields: BTreeMap<String, Field>,
    /// Fleet's sentence for the last save or removal it refused, by tracker.
    pub refused: BTreeMap<String, String>,
    pub keys: BTreeMap<String, [FocusHandle; 3]>,
    /// A save or removal in flight, by tracker.
    acts: BTreeMap<String, Task<()>>,
    _read: Option<Task<()>>,
}

/// A tracker's name as he reads it: `shortcut` is Shortcut.
pub fn tracker_said(tracker: &str) -> String {
    let mut letters = tracker.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

impl SettingsOverlay {
    /// Ask Fleet which trackers want a token, as Settings opens and after a save.
    pub fn read_trackers(&mut self, cx: &mut Context<Self>) {
        let sent = self.wire.tracker_tokens(cx);
        self.trackers._read = Some(cx.spawn(async move |this, cx| {
            let answer = sent.await;
            let _ = this.update(cx, |this, cx| {
                this.take_trackers(answer.map(|list| list.trackers).map_err(|why| why.said), cx);
            });
        }));
    }

    fn take_trackers(&mut self, rows: Result<Vec<TrackerTokenRow>, String>, cx: &mut Context<Self>) {
        if let Ok(rows) = &rows {
            for row in rows {
                self.trackers.keys.entry(row.tracker.clone()).or_insert_with(|| std::array::from_fn(|_| cx.focus_handle().tab_stop(true)));
            }
        }
        self.trackers.rows = Some(rows);
        cx.notify();
    }

    /// The rows Fleet listed, none while it reads or where it could not.
    pub fn tracker_rows(&self) -> &[TrackerTokenRow] {
        match &self.trackers.rows {
            Some(Ok(rows)) => rows,
            _ => &[],
        }
    }

    /// The card's stops in the order Tab reaches them: each row's Add or Replace, its field and Save while open, its Remove.
    pub fn tracker_stops(&self, cx: &App) -> Vec<FocusHandle> {
        let mut stops = Vec::new();
        for row in self.tracker_rows() {
            let Some(keys) = self.trackers.keys.get(&row.tracker) else { continue };
            stops.push(keys[REPLACE].clone());
            if row.kept {
                stops.push(keys[REMOVE].clone());
            }
            if let Some(field) = self.trackers.fields.get(&row.tracker) {
                stops.push(field.input.read(cx).focus_handle(cx));
                stops.push(keys[SAVE].clone());
            }
        }
        stops
    }

    /// Open the row's field and put the keys in it, or shut it where it is open.
    fn replace_tracker(&mut self, tracker: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.trackers.fields.remove(&tracker).is_some() {
            if let Some(keys) = self.trackers.keys.get(&tracker) {
                window.focus(&keys[REPLACE].clone(), cx);
            }
            cx.notify();
            return;
        }
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("Paste the token");
            state.set_masked(true, window, cx);
            state
        });
        let held = tracker.clone();
        let sub = cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.save_tracker(held.clone(), window, cx),
            // Save is off while the field is empty.
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        let focus = input.read(cx).focus_handle(cx);
        self.trackers.fields.insert(tracker, Field { input, _sub: sub });
        window.focus(&focus, cx);
        cx.notify();
    }

    fn tracker_typed(&self, tracker: &str, cx: &App) -> bool {
        self.trackers.fields.get(tracker).is_some_and(|field| !field.input.read(cx).value().trim().is_empty())
    }

    /// Send what is pasted. The field goes at once, so the token is held by the request alone; the list is read again
    /// once Fleet keeps it, and a refusal is Fleet's sentence under the row.
    fn save_tracker(&mut self, tracker: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.trackers.acts.contains_key(&tracker) {
            return;
        }
        let Some(token) = self.trackers.fields.get(&tracker).map(|field| field.input.read(cx).value().trim().to_string()).filter(|token| !token.is_empty()) else { return };
        self.trackers.fields.remove(&tracker);
        self.trackers.refused.remove(&tracker);
        if let Some(keys) = self.trackers.keys.get(&tracker) {
            window.focus(&keys[REPLACE].clone(), cx);
        }
        let sent = self.wire.save_tracker_token(&tracker, token, cx);
        let held = tracker.clone();
        self.trackers.acts.insert(
            tracker,
            cx.spawn(async move |this, cx| {
                let answer = sent.await;
                let _ = this.update(cx, |this, cx| {
                    this.trackers.acts.remove(&held);
                    match answer {
                        Ok(_) => this.read_trackers(cx),
                        Err(why) => {
                            this.trackers.refused.insert(held, why.said);
                        }
                    }
                    cx.notify();
                });
            }),
        );
        cx.notify();
    }

    /// Take the token out of this Mac's keychain. Fleet answers with the list as it then stands.
    fn remove_tracker(&mut self, tracker: String, cx: &mut Context<Self>) {
        if self.trackers.acts.contains_key(&tracker) {
            return;
        }
        self.trackers.refused.remove(&tracker);
        self.trackers.fields.remove(&tracker);
        let sent = self.wire.remove_tracker_token(&tracker, cx);
        let held = tracker.clone();
        self.trackers.acts.insert(
            tracker,
            cx.spawn(async move |this, cx| {
                let answer = sent.await;
                let _ = this.update(cx, |this, cx| {
                    this.trackers.acts.remove(&held);
                    match answer {
                        Ok(list) => this.take_trackers(Ok(list.trackers), cx),
                        Err(why) => {
                            this.trackers.refused.insert(held, why.said);
                        }
                    }
                    cx.notify();
                });
            }),
        );
        cx.notify();
    }

    /// The card: bones while Fleet reads, its sentence where it could not, and a row for each tracker. None where no
    /// tracker mod reads a token.
    pub fn render_trackers(&self, look: &Look, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let body: AnyElement = match &self.trackers.rows {
            None => labelled(
                div().id("trackers-loading").flex().flex_col().gap(look.length(token::SPACE_3)).child(bone(look, look.length(token::SPACE_12) * 3.0, look.length(token::SPACE_3))).child(bone(look, look.length(token::SPACE_12) * 2.0, look.length(token::SPACE_3))),
                Role::Image,
                "Loading",
            )
            .into_any_element(),
            Some(Err(why)) => labelled(div().id("trackers-failed").child(refusal(look, why.clone())), Role::Status, why.clone()).into_any_element(),
            Some(Ok(rows)) if rows.is_empty() => return None,
            Some(Ok(rows)) => div().flex().flex_col().gap(look.length(token::SPACE_4)).children(rows.iter().map(|row| self.render_tracker(row, look, window, cx))).into_any_element(),
        };
        Some(labelled(card(look, "card-trackers", TITLE, None, vec![body]), Role::Region, TITLE).into_any_element())
    }

    fn render_tracker(&self, row: &TrackerTokenRow, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(keys) = self.trackers.keys.get(&row.tracker).cloned() else { return div().into_any_element() };
        let tracker = row.tracker.clone();
        let name = tracker_said(&tracker);
        let busy = self.trackers.acts.contains_key(&tracker);
        let off = !self.live || busy;
        let open = self.trackers.fields.contains_key(&tracker);
        let glyph16 = |glyph: &'static str, ink: Hsla| svg().path(icon_path(glyph)).flex_none().size(look.length(token::SPACE_4)).text_color(ink);
        let (glyph, ink, state) = if row.kept { ("check", look.color(token::STATUS_COMPLETED_SUCCESS), "Token kept on this Mac") } else { ("key", look.color(token::DEGRADED), "No token on this Mac") };
        let state = labelled(div().id(SharedString::from(format!("tracker-{tracker}-state"))).flex_none().flex().tooltip(tip(state)).child(glyph16(glyph, ink)), Role::Image, state);
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(name.clone())))
            .children(row.how.clone().map(|how| div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(how))));
        // Add or Replace, then Remove, each in a column of its own width on every row, so the rows' controls line up.
        let column = look.length(token::H_CONTROL) * 3.0;
        let cell = || div().flex_none().w(column).flex().justify_end();
        let said = match (open, row.kept) {
            (true, _) => "Cancel",
            (false, true) => "Replace",
            (false, false) => "Add",
        };
        let replace_name = match (open, row.kept) {
            (true, _) => format!("Cancel the token for {name}"),
            (false, true) => format!("Replace the token for {name}"),
            (false, false) => format!("Add a token for {name}"),
        };
        let held = tracker.clone();
        let replace = ringed(look, ghost_with(look, SharedString::from(format!("tracker-{tracker}-replace")), None, said, off), &keys[REPLACE], window)
            .track_focus(&keys[REPLACE])
            .when(!off, |button| button.on_click(cx.listener(move |this, _, window, cx| this.replace_tracker(held.clone(), window, cx))));
        let held = tracker.clone();
        let remove = row.kept.then(|| {
            let button = ringed(look, ghost_with(look, SharedString::from(format!("tracker-{tracker}-remove")), Some("trash-2"), "Remove", off), &keys[REMOVE], window)
                .track_focus(&keys[REMOVE])
                .when(!off, |button| button.on_click(cx.listener(move |this, _, _, cx| this.remove_tracker(held.clone(), cx))));
            labelled(button, Role::Button, format!("Remove the token for {name}"))
        });
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .child(state)
            .child(words)
            .child(cell().child(labelled(replace, Role::Button, replace_name)))
            .child(cell().children(remove));
        let field = self.trackers.fields.get(&tracker).map(|field| {
            let typed = self.tracker_typed(&tracker, cx);
            let input = labelled(
                div()
                    .id(SharedString::from(format!("tracker-{tracker}-token")))
                    .flex_1()
                    .min_w_0()
                    .h(look.length(token::H_CONTROL_SM))
                    .px(look.length(token::SPACE_2))
                    .flex()
                    .items_center()
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_DEFAULT))
                    .bg(look.color(token::BG_RAISED))
                    .child(div().flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_XS)).child(Input::new(&field.input).appearance(false))),
                Role::TextInput,
                format!("Token for {name}"),
            );
            let held = tracker.clone();
            let save_off = off || !typed;
            let save = ringed(look, super::change_band::filled(look, SharedString::from(format!("tracker-{tracker}-save")), "Save", save_off), &keys[SAVE], window)
                .track_focus(&keys[SAVE])
                .tooltip(tip("Keep the token in this Mac's keychain"))
                .when(!save_off, |button| button.on_click(cx.listener(move |this, _, window, cx| this.save_tracker(held.clone(), window, cx))));
            let make = row.url.clone().map(|url| {
                let button = ghost_with(look, SharedString::from(format!("tracker-{tracker}-make")), Some("external-link"), "Make one", false).tooltip(tip(format!("Open {url}"))).on_click(cx.listener(move |this, _, _, cx| this.wire.open_link(&url, cx)));
                labelled(button, Role::Link, format!("Make a token for {name}"))
            });
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                // Under the words, past the state's column.
                .pl(look.length(token::SPACE_4) + look.length(token::SPACE_3))
                .child(input)
                .child(labelled(save, Role::Button, format!("Save the token for {name}")))
                .children(make)
        });
        let refused = self.trackers.refused.get(&tracker).map(|said| {
            labelled(
                div()
                    .id(SharedString::from(format!("tracker-{tracker}-refused")))
                    .flex()
                    .items_start()
                    .gap(look.length(token::SPACE_2))
                    .pl(look.length(token::SPACE_4) + look.length(token::SPACE_3))
                    .child(labelled(div().id(SharedString::from(format!("tracker-{tracker}-refused-state"))).flex_none().tooltip(tip("Refused")).child(glyph16("ban", look.color(token::DEGRADED))), Role::Image, "Refused"))
                    .child(div().flex_1().min_w_0().child(refusal(look, said.clone()))),
                Role::Status,
                said.clone(),
            )
        });
        labelled(div().id(SharedString::from(format!("tracker-{tracker}"))).flex().flex_col().gap(look.length(token::SPACE_2)).child(head).children(field).children(refused), Role::Group, name).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::super::mock::{mock_trackers, MockFleet};
    use super::super::wire::Wire;
    use super::*;

    /// The window's outermost element, which clears the book of what was drawn each frame, as the app's own root does.
    struct Rooted(Entity<SettingsOverlay>);

    impl Render for Rooted {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::labels::label_root(div().size_full().child(self.0.clone()))
        }
    }

    /// Settings open on Mods › Tracker, on a mock Fleet listing Shortcut, whose token is kept, and Linear, which has none.
    fn opened(cx: &mut TestAppContext) -> (Entity<SettingsOverlay>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (root, cx) = cx.add_window_view(|window, cx| {
            Rooted(cx.new(|cx| {
                let mut fleet = MockFleet::new();
                fleet.trackers = mock_trackers();
                SettingsOverlay::new(Wire::Mock(Box::new(fleet)), window, cx)
            }))
        });
        let overlay = cx.update(|_, cx| root.read(cx).0.clone());
        cx.update(|window, _| window.activate_window());
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1000.)));
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.show(None, false, window, cx)));
        draw(cx);
        cx.update(|_, cx| overlay.update(cx, |this, cx| this.pick("bridge:tracker", cx)));
        for _ in 0..3 {
            draw(cx);
        }
        (overlay, cx)
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn drawn(cx: &mut VisualTestContext, role: Role, name: &str) -> bool {
        cx.update(|window, cx| super::super::view::bounds_of(window, cx, role, name).is_some())
    }

    fn click(cx: &mut VisualTestContext, role: Role, name: &str) {
        let at = cx.update(|window, cx| super::super::view::bounds_of(window, cx, role, name)).unwrap_or_else(|| panic!("{name} is drawn")).center();
        cx.simulate_click(at, Modifiers::default());
        for _ in 0..2 {
            draw(cx);
        }
    }

    fn calls(overlay: &Entity<SettingsOverlay>, cx: &mut VisualTestContext) -> Vec<String> {
        overlay.read_with(cx, |this, _| match &this.wire {
            Wire::Mock(mock) => mock.tracker_calls.clone(),
            Wire::Live(_) => Vec::new(),
        })
    }

    #[gpui::test]
    fn the_tracker_page_lists_each_tracker_with_its_state_and_remove_takes_its_token_out(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx);
        assert!(drawn(cx, Role::Region, TITLE));
        assert!(drawn(cx, Role::Group, "Shortcut") && drawn(cx, Role::Group, "Linear"), "a row for each tracker Fleet listed");
        assert!(drawn(cx, Role::Image, "Token kept on this Mac") && drawn(cx, Role::Image, "No token on this Mac"), "each state is a glyph with words");
        assert!(drawn(cx, Role::Button, "Replace the token for Shortcut") && drawn(cx, Role::Button, "Add a token for Linear"));
        assert!(!drawn(cx, Role::Button, "Remove the token for Linear"), "none is kept, so none is removed");
        let columns = cx.update(|window, cx| {
            let at = |name: &str| super::super::view::bounds_of(window, cx, Role::Button, name).map(|bounds| bounds.right());
            (at("Replace the token for Shortcut"), at("Add a token for Linear"))
        });
        assert_eq!(columns.0, columns.1, "Replace and Add end in one column down the list");
        click(cx, Role::Button, "Remove the token for Shortcut");
        assert_eq!(calls(&overlay, cx), ["remove_tracker_token:shortcut"]);
        assert!(!drawn(cx, Role::Image, "Token kept on this Mac"), "the list Fleet answered with is drawn");
        assert!(drawn(cx, Role::Button, "Add a token for Shortcut"));
    }

    #[gpui::test]
    fn add_opens_a_masked_field_that_keeps_no_draft_and_save_sends_the_token(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx);
        click(cx, Role::Button, "Add a token for Linear");
        assert!(drawn(cx, Role::TextInput, "Token for Linear"));
        assert!(drawn(cx, Role::Link, "Make a token for Linear"), "where the token is made");
        cx.simulate_input("lin-secret-token");
        draw(cx);
        let field = overlay.read_with(cx, |this, _| this.trackers.fields.get("linear").map(|field| field.input.clone())).expect("the field is open");
        assert!(cx.update(|_, cx| field.read(cx).value() == "lin-secret-token"), "the keys went into the field");
        assert!(!cx.update(|_, cx| crate::drafts::holds("lin-secret-token", cx)), "a token is never kept as a draft");
        click(cx, Role::Button, "Save the token for Linear");
        assert_eq!(calls(&overlay, cx), ["save_tracker_token:linear"]);
        assert!(!drawn(cx, Role::TextInput, "Token for Linear"), "the field goes once the token is sent");
        assert!(drawn(cx, Role::Button, "Replace the token for Linear"), "the list is read again, and says it is kept");
    }
}
